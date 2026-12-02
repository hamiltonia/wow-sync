//! Reading and writing one game version's folder in the shared folder.
//!
//! A snapshot counts only when its description parses and its archive is there with the size the
//! description names. The archive is written first and the description last, so a reader never
//! sees a description for data that is not there; anything else is "still arriving".

use crate::desc::{
    archive_file_name, desc_file_name, parse_id, Kind, SnapshotDesc, ARCHIVE_EXT, DESC_LIMIT,
    FORMAT,
};
use crate::error::{io_at, Result, SnapError};
use crate::util::{read_bounded, write_atomic};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A half-written snapshot younger than this means "wait"; older ones are left alone.
pub const INFLIGHT_MS: i64 = 60 * 60 * 1000;
/// A temporary archive older than this is abandoned, whoever wrote it.
pub const STALE_TMP_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone)]
pub struct Listed {
    pub desc: SnapshotDesc,
    /// The archive is present with the described size.
    pub complete: bool,
    /// When the description file last changed (ms since 1970); a young one is not pruned.
    pub touched_ms: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Listing {
    /// Sorted by id, oldest first.
    pub addons: Vec<Listed>,
    pub settings: Vec<Listed>,
    /// Something is arriving: an incomplete snapshot or an archive without its description,
    /// recent enough to be in flight.
    pub arriving: bool,
    /// A description written by a newer app was seen (and skipped).
    pub newer_format: bool,
    pub warnings: Vec<String>,
}

impl Listing {
    pub fn of(&self, kind: Kind) -> &[Listed] {
        match kind {
            Kind::Addons => &self.addons,
            Kind::Settings => &self.settings,
        }
    }

    pub fn find(&self, kind: Kind, id: &str) -> Option<&Listed> {
        self.of(kind).iter().find(|l| l.desc.id == id)
    }

    /// The newest id of either kind, so a new snapshot sorts after everything this computer sees.
    pub fn newest_id(&self) -> Option<&str> {
        self.addons
            .iter()
            .chain(&self.settings)
            .map(|l| l.desc.id.as_str())
            .max()
    }

    /// Newest complete snapshot that can be current.
    pub fn newest_normal(&self, kind: Kind) -> Option<&Listed> {
        self.of(kind)
            .iter()
            .rev()
            .find(|l| l.complete && l.desc.eligible())
    }

    /// The archive file id behind add-ons snapshot `id`.
    pub fn addons_archive(&self, id: &str) -> Option<&str> {
        self.find(Kind::Addons, id).map(|l| l.desc.archive.as_str())
    }

    /// The group's current add-ons and settings (R-05/R-07): the newest settings snapshot that
    /// was taken with the current add-ons' archive.
    pub fn current(&self) -> (Option<&Listed>, Option<&Listed>) {
        let Some(a) = self.newest_normal(Kind::Addons) else {
            return (None, None);
        };
        let s = self.settings.iter().rev().find(|l| {
            l.complete
                && l.desc.eligible()
                && l.desc
                    .addons
                    .as_deref()
                    .and_then(|id| self.addons_archive(id))
                    == Some(a.desc.archive.as_str())
        });
        (Some(a), s)
    }
}

#[derive(Debug, Clone)]
pub struct Store {
    /// `<group>\v2\<variant>`
    pub dir: PathBuf,
}

impl Store {
    pub fn new(group_dir: &Path, variant: &str) -> Store {
        Store {
            dir: crate::layout::variant_dir(group_dir, variant),
        }
    }

    pub fn kind_dir(&self, kind: Kind) -> PathBuf {
        self.dir.join(kind.dir())
    }

    /// A description that names this archive never leaves the kind folder: an archive name that
    /// is not a snapshot id gets a name no file has.
    pub fn archive_path(&self, kind: Kind, archive_id: &str) -> PathBuf {
        let name = if parse_id(archive_id).is_some() {
            archive_file_name(archive_id)
        } else {
            format!("invalid-archive-name.{ARCHIVE_EXT}.invalid")
        };
        self.kind_dir(kind).join(name)
    }

    pub fn tmp_archive_path(&self, kind: Kind, id: &str) -> PathBuf {
        self.kind_dir(kind)
            .join(format!("{}.tmp", archive_file_name(id)))
    }

    pub fn ensure(&self) -> Result<()> {
        for k in [Kind::Addons, Kind::Settings] {
            let d = self.kind_dir(k);
            std::fs::create_dir_all(&d).map_err(|e| io_at(&d, &e))?;
        }
        Ok(())
    }

    /// Cheap fingerprint of the shared folder (names, sizes, times) to see whether anything
    /// changed since the last look; reads no file contents.
    pub fn signature(&self) -> String {
        let mut s = String::new();
        for k in [Kind::Addons, Kind::Settings] {
            let Ok(rd) = std::fs::read_dir(self.kind_dir(k)) else {
                s.push('-');
                continue;
            };
            let mut items: Vec<String> = rd
                .flatten()
                .map(|e| {
                    let md = e.metadata().ok();
                    let (len, mt) = md
                        .map(|m| {
                            let t = m
                                .modified()
                                .ok()
                                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                                .map_or(0, |d| d.as_millis());
                            (m.len(), t)
                        })
                        .unwrap_or((0, 0));
                    format!("{}:{len}:{mt}", e.file_name().to_string_lossy())
                })
                .collect();
            items.sort();
            s.push_str(&items.join(","));
            s.push('|');
        }
        s
    }

    pub fn list(&self, now_ms: i64) -> Result<Listing> {
        let mut out = Listing::default();
        for kind in [Kind::Addons, Kind::Settings] {
            let dir = self.kind_dir(kind);
            let rd = match std::fs::read_dir(&dir) {
                Ok(r) => r,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(io_at(&dir, &e)),
            };
            let mut archives: HashMap<String, (u64, i64)> = HashMap::new();
            let mut descs: Vec<(SnapshotDesc, i64)> = Vec::new();
            let mut tmps: Vec<i64> = Vec::new();
            let suffix = format!(".{ARCHIVE_EXT}");
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                let md = e.metadata().ok();
                let mtime = md
                    .as_ref()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_millis() as i64);
                if let Some(id) = name.strip_suffix(&suffix) {
                    archives.insert(id.to_string(), (md.map_or(0, |m| m.len()), mtime));
                } else if name.ends_with(&format!("{suffix}.tmp")) {
                    tmps.push(mtime);
                } else if let Some(id) = name.strip_suffix(".json") {
                    if parse_id(id).is_none() {
                        continue;
                    }
                    match read_bounded(&e.path(), DESC_LIMIT) {
                        Ok(Some(b)) => match serde_json::from_slice::<SnapshotDesc>(&b) {
                            Ok(d) if d.format > FORMAT => out.newer_format = true,
                            Ok(d) if d.id == id && d.kind == kind => {
                                if parse_id(&d.archive).is_some() {
                                    descs.push((d, mtime));
                                } else {
                                    out.warnings.push(format!("{name} cannot be read"));
                                }
                            }
                            Ok(_) => out.warnings.push(format!("{name} does not match its name")),
                            Err(_) => {
                                // A newer app may have changed the shape; an older shared file
                                // may be damaged. Either way it is not used.
                                if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&b) {
                                    if v.get("format").and_then(|f| f.as_u64()).unwrap_or(0)
                                        > FORMAT as u64
                                    {
                                        out.newer_format = true;
                                        continue;
                                    }
                                }
                                out.warnings.push(format!("{name} cannot be read"));
                            }
                        },
                        Ok(None) => {}
                        Err(_) => out.warnings.push(format!("{name} cannot be read")),
                    }
                }
            }
            if tmps.iter().any(|t| now_ms - t < INFLIGHT_MS) {
                out.arriving = true;
            }
            let described: std::collections::HashSet<&str> =
                descs.iter().map(|(d, _)| d.archive.as_str()).collect();
            for (id, (_, mtime)) in &archives {
                let own_desc = descs.iter().any(|(d, _)| &d.id == id);
                if !described.contains(id.as_str()) && !own_desc && now_ms - mtime < INFLIGHT_MS {
                    out.arriving = true;
                }
            }
            descs.sort_by(|a, b| a.0.id.cmp(&b.0.id));
            for (d, touched_ms) in descs {
                let complete = archives
                    .get(&d.archive)
                    .is_some_and(|(sz, _)| *sz == d.size);
                if !complete && now_ms - d.created_unix_ms < INFLIGHT_MS {
                    out.arriving = true;
                } else if !complete {
                    out.warnings.push(format!(
                        "The {} snapshot of {} from {} was removed or never finished arriving; the group is using the previous one.",
                        kind.word(),
                        crate::util::compact_utc(d.created_unix_ms / 1000),
                        d.computer_name
                    ));
                }
                let l = Listed {
                    desc: d,
                    complete,
                    touched_ms,
                };
                match kind {
                    Kind::Addons => out.addons.push(l),
                    Kind::Settings => out.settings.push(l),
                }
            }
        }
        Ok(out)
    }

    /// Moves a finished temporary archive into place.
    pub fn commit_archive(&self, kind: Kind, id: &str) -> Result<()> {
        let from = self.tmp_archive_path(kind, id);
        let to = self.archive_path(kind, id);
        std::fs::rename(&from, &to).map_err(|e| io_at(&to, &e))
    }

    /// Writes the description (last, atomically): this is what makes a snapshot visible.
    pub fn write_desc(&self, d: &SnapshotDesc) -> Result<()> {
        let p = self.kind_dir(d.kind).join(desc_file_name(&d.id));
        let b = serde_json::to_vec_pretty(d).map_err(|e| SnapError::Io(e.to_string()))?;
        write_atomic(&p, &b)
    }

    pub fn delete_desc(&self, kind: Kind, id: &str) -> Result<()> {
        let p = self.kind_dir(kind).join(desc_file_name(id));
        match std::fs::remove_file(&p) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(io_at(&p, &e)),
        }
    }

    pub fn delete_archive(&self, kind: Kind, archive_id: &str) -> Result<()> {
        if parse_id(archive_id).is_none() {
            return Err(SnapError::Refused(
                "That archive name is not a snapshot id; it was left alone.".into(),
            ));
        }
        let p = self.archive_path(kind, archive_id);
        match std::fs::remove_file(&p) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(io_at(&p, &e)),
        }
    }

    /// Rewrites a description unchanged so its file time is new: other computers' prune then
    /// keeps the snapshot while a new reference to its archive is still on its way to them.
    pub fn touch_desc(&self, d: &SnapshotDesc) -> Result<()> {
        self.write_desc(d)
    }

    /// Removes temporary archives left by a publish that never finished: this computer's own
    /// (nothing of ours is writing when this runs) and anyone's older than `STALE_TMP_MS`.
    /// Returns how many were removed.
    pub fn clean_tmps(&self, now_ms: i64, own_key: &str) -> usize {
        let suffix = format!(".{ARCHIVE_EXT}.tmp");
        let mut n = 0;
        for k in [Kind::Addons, Kind::Settings] {
            let Ok(rd) = std::fs::read_dir(self.kind_dir(k)) else {
                continue;
            };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                let Some(id) = name.strip_suffix(&suffix) else {
                    continue;
                };
                let Some(p) = parse_id(id) else { continue };
                let mtime = e
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(i64::MAX, |d| d.as_millis() as i64);
                if (p.computer == own_key || now_ms - mtime > STALE_TMP_MS)
                    && std::fs::remove_file(e.path()).is_ok()
                {
                    n += 1;
                }
            }
        }
        n
    }
}
