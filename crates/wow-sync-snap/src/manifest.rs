//! Size and modification-time manifests of a folder: the base record and the quiet change check.
//! Nothing here reads file contents.

use crate::error::{io_at, Result, SnapError};
use std::io::{BufRead, Write};
use std::path::Path;

/// Which files of a folder take part in a snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    /// Everything (the add-ons folder).
    All,
    /// `WTF\Account` without backups and without the server-synced cache files (R-04).
    Settings,
}

impl Filter {
    /// True when a file with this name is not part of the snapshot.
    pub fn excludes(self, file_name: &str) -> bool {
        match self {
            Filter::All => false,
            Filter::Settings => {
                let n = file_name.to_ascii_lowercase();
                n.ends_with(".bak")
                    || n.ends_with(".old")
                    || n == "config-cache.wtf"
                    || n == "bindings-cache.wtf"
                    || n == "macros-cache.txt"
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Relative path with `/` separators.
    pub path: String,
    pub dir: bool,
    pub size: u64,
    pub mtime_ns: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Manifest {
    /// Sorted by path.
    pub entries: Vec<Entry>,
    /// Links and special files left out, relative paths (first few only).
    pub skipped: Vec<String>,
    pub skipped_count: u64,
}

impl Manifest {
    pub fn files(&self) -> u64 {
        self.entries.iter().filter(|e| !e.dir).count() as u64
    }
    pub fn bytes(&self) -> u64 {
        self.entries.iter().map(|e| e.size).sum()
    }
    /// Same entries (path, kind, size, mtime). Skipped entries do not take part.
    pub fn same_as(&self, other: &Manifest) -> bool {
        self.entries == other.entries
    }
    /// The first differing path, for the log.
    pub fn first_difference(&self, other: &Manifest) -> Option<String> {
        let (mut a, mut b) = (self.entries.iter(), other.entries.iter());
        loop {
            match (a.next(), b.next()) {
                (None, None) => return None,
                (Some(x), Some(y)) if x == y => {}
                (Some(x), _) => return Some(x.path.clone()),
                (None, Some(y)) => return Some(y.path.clone()),
            }
        }
    }
}

fn mtime_ns(m: &std::fs::Metadata) -> i64 {
    match m.modified() {
        Ok(t) => match t.duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => d.as_nanos().min(i64::MAX as u128) as i64,
            Err(e) => -(e.duration().as_nanos().min(i64::MAX as u128) as i64),
        },
        Err(_) => 0,
    }
}

const SKIP_NOTE_LIMIT: usize = 8;

/// Walks `root` without following links. Links and special files are left out and counted.
/// A missing root is an empty manifest.
pub fn walk(root: &Path, filter: Filter) -> Result<Manifest> {
    let mut m = Manifest::default();
    match std::fs::symlink_metadata(root) {
        Ok(md) if md.is_dir() && !md.file_type().is_symlink() => {}
        Ok(_) => {
            return Err(SnapError::Refused(format!(
                "{} is not a plain folder",
                root.display()
            )))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(m),
        Err(e) => return Err(io_at(root, &e)),
    }
    walk_dir(root, "", filter, &mut m)?;
    m.entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(m)
}

fn walk_dir(dir: &Path, rel: &str, filter: Filter, m: &mut Manifest) -> Result<()> {
    let rd = std::fs::read_dir(dir).map_err(|e| io_at(dir, &e))?;
    for item in rd {
        let item = item.map_err(|e| io_at(dir, &e))?;
        let name = item.file_name();
        let Some(name) = name.to_str() else {
            return Err(SnapError::Refused(format!(
                "a file name in {} is not valid text",
                dir.display()
            )));
        };
        let child = if rel.is_empty() {
            name.to_string()
        } else {
            format!("{rel}/{name}")
        };
        let ft = item.file_type().map_err(|e| io_at(&item.path(), &e))?;
        if ft.is_symlink() || !(ft.is_file() || ft.is_dir()) {
            m.skipped_count += 1;
            if m.skipped.len() < SKIP_NOTE_LIMIT {
                m.skipped.push(child);
            }
            continue;
        }
        if ft.is_dir() {
            m.entries.push(Entry {
                path: child.clone(),
                dir: true,
                size: 0,
                mtime_ns: 0,
            });
            walk_dir(&item.path(), &child, filter, m)?;
        } else {
            if filter.excludes(name) {
                continue;
            }
            let md = item.metadata().map_err(|e| io_at(&item.path(), &e))?;
            m.entries.push(Entry {
                path: child,
                dir: false,
                size: md.len(),
                mtime_ns: mtime_ns(&md),
            });
        }
    }
    Ok(())
}

const HEADER: &str = "wowsync-manifest/1";

pub fn save(path: &Path, m: &Manifest) -> Result<()> {
    let mut out = Vec::with_capacity(m.entries.len() * 64 + 32);
    writeln!(out, "{HEADER}").map_err(SnapError::from)?;
    for e in &m.entries {
        let p = serde_json::to_string(&e.path).expect("strings serialize");
        if e.dir {
            writeln!(out, "D {p}").map_err(SnapError::from)?;
        } else {
            writeln!(out, "F {} {} {p}", e.size, e.mtime_ns).map_err(SnapError::from)?;
        }
    }
    crate::util::write_atomic(path, &out)
}

/// `None` = no manifest. A damaged manifest is an error: the caller treats the folder as changed.
pub fn load(path: &Path) -> Result<Option<Manifest>> {
    let f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io_at(path, &e)),
    };
    let mut lines = std::io::BufReader::new(f).lines();
    let bad = || SnapError::Corrupt(format!("{} is damaged", path.display()));
    match lines.next() {
        Some(Ok(h)) if h == HEADER => {}
        _ => return Err(bad()),
    }
    let mut m = Manifest::default();
    for line in lines {
        let line = line.map_err(|e| io_at(path, &e))?;
        let (kind, rest) = line.split_once(' ').ok_or_else(bad)?;
        match kind {
            "D" => m.entries.push(Entry {
                path: serde_json::from_str(rest).map_err(|_| bad())?,
                dir: true,
                size: 0,
                mtime_ns: 0,
            }),
            "F" => {
                let mut it = rest.splitn(3, ' ');
                let size = it.next().and_then(|s| s.parse().ok()).ok_or_else(bad)?;
                let mtime_ns = it.next().and_then(|s| s.parse().ok()).ok_or_else(bad)?;
                let p = it.next().ok_or_else(bad)?;
                m.entries.push(Entry {
                    path: serde_json::from_str(p).map_err(|_| bad())?,
                    dir: false,
                    size,
                    mtime_ns,
                });
            }
            _ => return Err(bad()),
        }
    }
    Ok(Some(m))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wow_sync_adapters::testkit::TempDir;

    #[test]
    fn walk_save_load_round_trip_and_changes_are_seen() {
        let t = TempDir::new();
        let root = t.join("AddOns");
        std::fs::create_dir_all(root.join("A").join("sub")).unwrap();
        std::fs::write(root.join("A").join("a.lua"), b"hello").unwrap();
        std::fs::write(root.join("A").join("sub").join("b é.lua"), b"x").unwrap();
        let m1 = walk(&root, Filter::All).unwrap();
        assert_eq!(m1.files(), 2);
        assert_eq!(m1.bytes(), 6);
        let file = t.join("m.manifest");
        save(&file, &m1).unwrap();
        assert_eq!(load(&file).unwrap().unwrap(), m1);
        assert!(walk(&root, Filter::All).unwrap().same_as(&m1));
        std::fs::write(root.join("A").join("a.lua"), b"hello!").unwrap();
        let m2 = walk(&root, Filter::All).unwrap();
        assert!(!m2.same_as(&m1));
        assert_eq!(m2.first_difference(&m1).as_deref(), Some("A/a.lua"));
    }

    #[test]
    fn settings_filter_leaves_out_backups_and_server_caches() {
        let t = TempDir::new();
        let root = t.join("Account");
        std::fs::create_dir_all(root.join("ACC")).unwrap();
        for f in [
            "ACC/SavedVariables.lua",
            "ACC/x.lua.bak",
            "ACC/y.old",
            "ACC/config-cache.wtf",
            "ACC/Bindings-Cache.wtf",
            "ACC/macros-cache.txt",
            "ACC/macros-local.txt",
        ] {
            std::fs::write(root.join(f), b"1").unwrap();
        }
        let m = walk(&root, Filter::Settings).unwrap();
        let names: Vec<&str> = m
            .entries
            .iter()
            .filter(|e| !e.dir)
            .map(|e| e.path.as_str())
            .collect();
        assert_eq!(names, ["ACC/SavedVariables.lua", "ACC/macros-local.txt"]);
    }

    #[test]
    fn missing_root_is_empty() {
        let t = TempDir::new();
        assert!(walk(&t.join("nope"), Filter::All)
            .unwrap()
            .entries
            .is_empty());
    }
}
