//! The engine: one computer's view of its group, and everything it can do to the live folders and
//! the shared folder. All of it runs on the calling thread; the service wraps it in a lock.

use crate::archive::{self, Limits};
use crate::desc::{self, Kind, Role, SnapshotDesc, FORMAT};
use crate::error::{io_at, Result, SnapError};
use crate::gate::{WowGate, WowState};
use crate::manifest::{self, Filter, Manifest};
use crate::state::{self, Backup, BaseRef, Config, VState, VariantConfig};
use crate::status::*;
use crate::store::{Listed, Listing, Store};
use crate::util::{human_bytes, random_hex};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const KEEP_BACKUPS: usize = 2;
const PROGRESS_EVERY: Duration = Duration::from_millis(250);
/// After a failed action the engine waits this long (or for a change) before trying again.
pub const RETRY_AFTER_MS: i64 = 5 * 60 * 1000;

/// Shared between the engine and whoever reads status or cancels.
pub struct Hub {
    pub status: Mutex<StatusSnapshot>,
    pub cancel: AtomicBool,
    pub stopping: AtomicBool,
    pub log: LogSink,
    pub progress: ProgressSink,
    /// What the running operation is, in words (for `stop`).
    pub running: Mutex<Option<String>>,
    /// `--dev` only: log how long a quiet check took (never in normal runs, A-50).
    pub dev_timing: AtomicBool,
    /// Operations begun so far; a check that begins none was quiet.
    pub ops_started: std::sync::atomic::AtomicU64,
}

impl Hub {
    pub fn new(log: LogSink, progress: ProgressSink) -> Arc<Hub> {
        Arc::new(Hub {
            status: Mutex::new(StatusSnapshot::default()),
            cancel: AtomicBool::new(false),
            stopping: AtomicBool::new(false),
            log,
            progress,
            running: Mutex::new(None),
            dev_timing: AtomicBool::new(false),
            ops_started: std::sync::atomic::AtomicU64::new(0),
        })
    }

    pub fn silent() -> Arc<Hub> {
        Hub::new(Arc::new(|_| {}), Arc::new(|_| {}))
    }
}

#[derive(Default)]
pub(crate) struct VCache {
    pub sig: String,
    pub wow: Option<WowState>,
    pub last_full_ms: i64,
    pub dirty: bool,
    pub fail: Option<(i64, String, String)>,
    pub bad: HashSet<String>,
    pub a_changed: bool,
    pub s_changed: bool,
}

pub struct Engine {
    pub(crate) state_dir: PathBuf,
    pub(crate) hub: Arc<Hub>,
    pub(crate) gate: Arc<dyn WowGate>,
    pub(crate) clock: Arc<dyn Fn() -> i64 + Send + Sync>,
    pub(crate) cfg: Option<Config>,
    pub(crate) vs: HashMap<String, VState>,
    pub(crate) views: BTreeMap<String, VariantStatus>,
    pub(crate) cache: HashMap<String, VCache>,
    pub(crate) removed: bool,
    pub(crate) last_new_id: Option<String>,
    pub(crate) generation: u64,
    pub(crate) idle_ms: i64,
    pub(crate) status_file: Option<(String, i64)>,
    /// Why an earlier setup could not be carried over (shown on the setup page).
    pub(crate) upgrade_problem: Option<String>,
    /// Minutes local time is ahead of UTC, for naming snapshots by local time.
    pub offset_min: i32,
    pub(crate) full_checks: u64,
    /// Free bytes on the drive holding a folder; tests replace it.
    pub space_probe: fn(&Path) -> Option<u64>,
    /// Test hook: stop dead (as a crash would) at the nth step of a folder swap.
    pub(crate) crash_at: Option<usize>,
    pub(crate) crash_steps: usize,
    pub(crate) crashed: bool,
}

pub(crate) struct Meta {
    pub role: Role,
    pub parent: Option<String>,
    pub addons: Option<String>,
    pub restore_of: Option<String>,
    pub restored_over: Option<String>,
    pub conflict_with: Option<String>,
}

impl Meta {
    pub fn normal() -> Meta {
        Meta {
            role: Role::Normal,
            parent: None,
            addons: None,
            restore_of: None,
            restored_over: None,
            conflict_with: None,
        }
    }
}

pub fn filter_of(kind: Kind) -> Filter {
    match kind {
        Kind::Addons => Filter::All,
        Kind::Settings => Filter::Settings,
    }
}

pub fn info_of(d: &SnapshotDesc) -> SnapshotInfo {
    SnapshotInfo {
        id: d.id.clone(),
        kind: d.kind,
        computer_name: d.computer_name.clone(),
        created_unix_ms: d.created_unix_ms,
        size: d.size,
        files: d.files,
        role: d.role,
    }
}

pub fn top_folders(m: &Manifest) -> u64 {
    m.entries
        .iter()
        .filter(|e| e.dir && !e.path.contains('/'))
        .count() as u64
}

pub fn short(id: &str) -> String {
    id.rsplit('-').next().unwrap_or(id).to_string()
}

fn rename_retry(from: &Path, to: &Path) -> Result<()> {
    let mut last = None;
    for attempt in 0..6u64 {
        match std::fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last = Some(e);
                std::thread::sleep(Duration::from_millis(150 * (attempt + 1)));
            }
        }
    }
    Err(io_at(to, &last.expect("at least one attempt")))
}

impl Engine {
    pub fn open(
        state_dir: &Path,
        hub: Arc<Hub>,
        gate: Arc<dyn WowGate>,
        clock: Arc<dyn Fn() -> i64 + Send + Sync>,
    ) -> Result<Engine> {
        let mut e = Engine {
            state_dir: state_dir.to_path_buf(),
            hub,
            gate,
            clock,
            cfg: None,
            vs: HashMap::new(),
            views: BTreeMap::new(),
            cache: HashMap::new(),
            removed: false,
            last_new_id: None,
            generation: 0,
            idle_ms: 60_000,
            status_file: None,
            upgrade_problem: None,
            offset_min: wow_sync_adapters::sysinfo::local_offset_minutes(),
            space_probe: wow_sync_adapters::sysinfo::free_bytes,
            full_checks: 0,
            crash_at: None,
            crash_steps: 0,
            crashed: false,
        };
        e.reload()?;
        Ok(e)
    }

    /// Test hook: the swap stops without cleaning up at its nth step (0-based), the way a
    /// killed process would. `swap_steps` says how many steps a swap passed.
    #[doc(hidden)]
    pub fn crash_at_swap_step(&mut self, n: Option<usize>) {
        self.crash_at = n;
        self.crash_steps = 0;
        self.crashed = false;
    }

    #[doc(hidden)]
    pub fn swap_steps(&self) -> usize {
        self.crash_steps
    }

    #[doc(hidden)]
    pub fn swap_crashed(&self) -> bool {
        self.crashed
    }

    pub(crate) fn crash_point(&mut self) -> Result<()> {
        self.ensure_alive()?;
        if self.crash_at == Some(self.crash_steps) {
            self.crashed = true;
            return Err(SnapError::Io("injected crash".into()));
        }
        self.crash_steps += 1;
        Ok(())
    }

    /// A simulated dead process does nothing more: no journal write, no operation, no tick.
    pub(crate) fn ensure_alive(&self) -> Result<()> {
        if self.crashed {
            return Err(SnapError::Io("injected crash".into()));
        }
        Ok(())
    }

    /// Finishes or undoes a folder swap a crash interrupted (A-22): every folder is either
    /// fully the old one or fully the new one, never half-moved. Needs the game closed.
    pub(crate) fn recover_swaps(&mut self, vc: &VariantConfig) -> Result<()> {
        if self.crashed {
            // A simulated dead process does not recover itself.
            return Ok(());
        }
        let Some(j) = state::load_swap_journal(&self.state_dir, &vc.folder)? else {
            return Ok(());
        };
        self.require_closed(vc)?;
        let vs = self.vstate(&vc.folder);
        let exists = |p: &Path| std::fs::symlink_metadata(p).is_ok();
        let done = vs.backups.iter().any(|b| b.op == j.op)
            || (!j.undo
                && j.entries.iter().all(|e| !e.had_live)
                && j.entries
                    .iter()
                    .all(|e| exists(&e.live) && !exists(&e.source))
                && j.targets.iter().all(|t| {
                    let b = match t.kind {
                        Kind::Addons => &vs.addons_base,
                        Kind::Settings => &vs.settings_base,
                    };
                    b.as_ref().is_some_and(|b| b.id == t.id)
                }));
        if done {
            self.log("Finished recording an update that was interrupted");
            drop_expected(&j);
        } else {
            self.rollback_swap(vc, &j)?;
            self.log("Undid an update that was interrupted; your files are as they were before it");
        }
        state::remove_swap_journal(&self.state_dir, &vc.folder);
        clean_staging(&vc.work_dir());
        Ok(())
    }

    /// Puts every folder of an unfinished swap back and restores the manifests. A live folder
    /// that is not what the swap put there (created or changed after the crash, for example
    /// by the game) is never deleted: it moves to `backups\recovered-<op>-<kind>`.
    pub(crate) fn rollback_swap(&self, vc: &VariantConfig, j: &state::SwapJournal) -> Result<()> {
        let exists = |p: &Path| std::fs::symlink_metadata(p).is_ok();
        let work = vc.work_dir();
        let discard = work.join(format!("discard-{}", j.op));
        for en in j.entries.iter().rev() {
            let aside = |from: &Path| -> Result<()> {
                let gone = !exists(&en.source);
                if gone && j.undo && en.source.parent().is_some_and(|p| p.is_dir()) {
                    // The restored backup goes back where it came from.
                    return rename_retry(from, &en.source);
                }
                if gone && !j.undo && self.is_swapped_in(en) {
                    std::fs::create_dir_all(&discard).map_err(|e| io_at(&discard, &e))?;
                    return rename_retry(from, &discard.join(en.kind.dir()));
                }
                let keep =
                    work.join("backups")
                        .join(format!("recovered-{}-{}", j.op, en.kind.dir()));
                if let Some(p) = keep.parent() {
                    std::fs::create_dir_all(p).map_err(|e| io_at(p, &e))?;
                }
                rename_retry(from, &keep)?;
                self.log(format!(
                    "Kept the {} folder that appeared after an interrupted update in {}",
                    en.kind.word(),
                    keep.display()
                ));
                Ok(())
            };
            if en.had_live {
                if exists(&en.displaced) {
                    if exists(&en.live) {
                        aside(&en.live)?;
                    }
                    rename_retry(&en.displaced, &en.live)?;
                }
            } else if exists(&en.live) && !exists(&en.source) {
                aside(&en.live)?;
            }
            if exists(&en.saved_manifest) {
                std::fs::copy(&en.saved_manifest, &en.live_manifest)
                    .map_err(|e| io_at(&en.live_manifest, &e))?;
                let _ = std::fs::remove_file(&en.saved_manifest);
            } else if !en.had_live {
                let _ = std::fs::remove_file(&en.live_manifest);
            }
        }
        let _ = std::fs::remove_dir_all(&discard);
        drop_expected(j);
        Ok(())
    }

    /// The live folder is exactly what the swap moved in (nothing added, removed or changed).
    fn is_swapped_in(&self, en: &state::SwapEntry) -> bool {
        let Some(p) = &en.expected_manifest else {
            return false;
        };
        let Ok(Some(expected)) = manifest::load(p) else {
            return false;
        };
        manifest::walk(&en.live, filter_of(en.kind)).is_ok_and(|m| m.same_as(&expected))
    }

    /// Re-reads configuration and local state (after setup changed them).
    pub fn reload(&mut self) -> Result<()> {
        // An earlier version's setup is carried forward before anything reads the config.
        self.upgrade_problem = match crate::setup::migrate_if_needed(&self.state_dir) {
            Ok(true) => {
                (self.hub.log)("Carried this computer's earlier setup over to this version.");
                None
            }
            Ok(false) => None,
            Err(why) => {
                (self.hub.log)(&format!("Upgrade of the earlier setup failed: {why}"));
                Some(why)
            }
        };
        self.cfg = match state::load_config(&self.state_dir) {
            Ok(c) => c,
            // An unreadable enrollment is offered as setup again instead of ending the program.
            Err(SnapError::Corrupt(_)) => {
                (self.hub.log)(
                    "The saved setup could not be read; this computer needs setting up again.",
                );
                None
            }
            Err(e) => return Err(e),
        };
        self.vs.clear();
        self.views.clear();
        self.cache.clear();
        self.removed = false;
        if let Some(c) = &self.cfg {
            for v in &c.variants {
                self.vs.insert(
                    v.folder.clone(),
                    state::load_vstate(&self.state_dir, &v.folder)?,
                );
                self.cache.insert(
                    v.folder.clone(),
                    VCache {
                        dirty: true,
                        ..Default::default()
                    },
                );
            }
        }
        self.publish_status();
        Ok(())
    }

    pub fn status(&self) -> StatusSnapshot {
        self.hub.status.lock().unwrap().clone()
    }

    pub fn config(&self) -> Option<&Config> {
        self.cfg.as_ref()
    }

    pub(crate) fn now(&self) -> i64 {
        (self.clock)()
    }

    pub(crate) fn log(&self, s: impl AsRef<str>) {
        (self.hub.log)(s.as_ref());
    }

    /// Refuses, before anything is written, when the drive holding `dir` lacks `need` bytes
    /// plus a safety margin. An unreadable figure never blocks.
    pub(crate) fn require_space(&self, dir: &Path, need: u64, what: &str) -> Result<()> {
        const MARGIN: u64 = 256 * 1024 * 1024;
        let mut probe = dir;
        while !probe.exists() {
            let Some(p) = probe.parent() else {
                return Ok(());
            };
            probe = p;
        }
        let Some(free) = (self.space_probe)(probe) else {
            return Ok(());
        };
        let want = need.saturating_add(MARGIN);
        if free < want {
            return Err(SnapError::Refused(format!(
                "Not enough free disk space for {what}: about {} are needed and {} are free on the drive that holds {}. Free some space and try again; nothing was changed.",
                human_bytes(want),
                human_bytes(free),
                probe.display()
            )));
        }
        Ok(())
    }

    /// `settings from LENOVOFISH, 2 Dec 03:41:07`: how a snapshot is named in logs and lists.
    pub(crate) fn name_of(&self, d: &SnapshotDesc) -> String {
        crate::util::snapshot_name(d.kind, &d.computer_name, d.created_unix_ms, self.offset_min)
    }

    pub(crate) fn begin_op(&self) {
        self.hub
            .ops_started
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if !self.hub.stopping.load(Ordering::Relaxed) {
            self.hub.cancel.store(false, Ordering::Relaxed);
        }
    }

    pub(crate) fn cfg(&self) -> Result<&Config> {
        self.cfg
            .as_ref()
            .ok_or_else(|| SnapError::Refused("This computer is not set up yet.".into()))
    }

    pub(crate) fn vcfg(&self, folder: &str) -> Result<VariantConfig> {
        self.cfg()?
            .variant(folder)
            .cloned()
            .ok_or_else(|| SnapError::NotFound(format!("No game version {folder} is set up.")))
    }

    pub(crate) fn store(&self, vc: &VariantConfig) -> Result<Store> {
        Ok(Store::new(&self.cfg()?.group_dir(), &vc.folder))
    }

    pub(crate) fn vstate(&self, folder: &str) -> VState {
        self.vs.get(folder).cloned().unwrap_or_default()
    }

    pub(crate) fn set_vstate(&mut self, folder: &str, s: VState) -> Result<()> {
        state::save_vstate(&self.state_dir, folder, &s)?;
        self.vs.insert(folder.to_string(), s);
        Ok(())
    }

    pub(crate) fn list(&self, vc: &VariantConfig) -> Result<Listing> {
        self.store(vc)?.list(self.now())
    }

    pub(crate) fn guard_active(&self) -> Result<()> {
        if self.removed {
            return Err(SnapError::Refused(
                "This computer was removed from the group. Set it up again to take part.".into(),
            ));
        }
        Ok(())
    }

    pub(crate) fn require_closed(&self, vc: &VariantConfig) -> Result<()> {
        if self.gate.state(&vc.dir()).closed() {
            Ok(())
        } else {
            Err(SnapError::WowRunning)
        }
    }

    pub(crate) fn require_ready(&self, vc: &VariantConfig, l: &Listing) -> Result<()> {
        self.guard_active()?;
        if l.newer_format {
            return Err(SnapError::NewerFormat);
        }
        if l.arriving {
            return Err(SnapError::Incomplete(
                "Waiting for the shared folder to finish syncing.".into(),
            ));
        }
        self.require_closed(vc)
    }

    /// Reports progress at most four times a second, plus once when the step is complete.
    pub(crate) fn ticker(
        &self,
        folder: &str,
        kind: Kind,
        phase: Phase,
    ) -> impl FnMut(archive::Counts) {
        let hub = self.hub.clone();
        let folder = folder.to_string();
        let mut last: Option<Instant> = None;
        move |c| {
            let due = last.is_none_or(|t| t.elapsed() >= PROGRESS_EVERY);
            let finished =
                c.bytes_total > 0 && c.bytes_done >= c.bytes_total && c.files_done >= c.files_total;
            if due || finished {
                last = Some(Instant::now());
                (hub.progress)(&ProgressEvent {
                    variant: folder.clone(),
                    kind,
                    phase,
                    files_done: c.files_done,
                    files_total: c.files_total,
                    done: c.bytes_done,
                    total: c.bytes_total,
                });
            }
        }
    }

    pub(crate) fn walk(&self, vc: &VariantConfig, kind: Kind) -> Result<Manifest> {
        manifest::walk(&vc.live_dir(kind), filter_of(kind))
    }

    /// (is it different from the base, the manifest just taken)
    pub(crate) fn changed(&self, vc: &VariantConfig, kind: Kind) -> Result<(bool, Manifest)> {
        let m = self.walk(vc, kind)?;
        let vs = self.vstate(&vc.folder);
        let base = match kind {
            Kind::Addons => &vs.addons_base,
            Kind::Settings => &vs.settings_base,
        };
        let changed = if base.is_none() {
            m.files() > 0
        } else {
            match manifest::load(&state::manifest_path(&self.state_dir, &vc.folder, kind)) {
                Ok(Some(bm)) => !m.same_as(&bm),
                _ => true,
            }
        };
        Ok((changed, m))
    }

    pub(crate) fn next_id(&mut self, l: &Listing) -> Result<String> {
        let key = self.cfg()?.computer_key.clone();
        let newest = [l.newest_id(), self.last_new_id.as_deref()]
            .into_iter()
            .flatten()
            .max()
            .map(str::to_string);
        let id = desc::new_id(self.now(), &key, newest.as_deref());
        self.last_new_id = Some(id.clone());
        Ok(id)
    }

    fn make_desc(
        &self,
        vc: &VariantConfig,
        kind: Kind,
        id: &str,
        archive: &str,
        info: &archive::ArchiveInfo,
        meta: Meta,
    ) -> Result<SnapshotDesc> {
        let c = self.cfg()?;
        Ok(SnapshotDesc {
            format: FORMAT,
            kind,
            id: id.to_string(),
            computer: c.computer_key.clone(),
            computer_name: c.computer_name.clone(),
            created_unix_ms: self.now(),
            product: vc.product.clone(),
            archive: archive.to_string(),
            size: info.size,
            sha256: info.sha256.clone(),
            files: info.files,
            bytes: info.bytes,
            parent: meta.parent,
            addons: meta.addons,
            restore_of: meta.restore_of,
            restored_over: meta.restored_over,
            role: meta.role,
            conflict_with: meta.conflict_with,
            resolved: false,
            referenced_unix_ms: None,
        })
    }

    /// Writes the archive of `m` (just walked from the live folder) to its temporary file and
    /// checks that the folder did not change meanwhile. Nothing is visible to others yet.
    pub(crate) fn stage(
        &mut self,
        vc: &VariantConfig,
        kind: Kind,
        id: &str,
        m: &Manifest,
    ) -> Result<archive::ArchiveInfo> {
        let store = self.store(vc)?;
        store.ensure()?;
        self.require_space(
            &store.kind_dir(kind),
            m.bytes() / 2,
            if kind == Kind::Addons {
                "saving add-ons"
            } else {
                "sharing settings"
            },
        )?;
        let tmp = store.tmp_archive_path(kind, id);
        self.set_activity(&vc.folder, Activity::Publishing);
        let mut tick = self.ticker(&vc.folder, kind, Phase::Publishing);
        let info = archive::create(&vc.live_dir(kind), m, &tmp, &self.hub.cancel, &mut tick)?;
        let again = self.walk(vc, kind)?;
        if !again.same_as(m) {
            let _ = std::fs::remove_file(&tmp);
            self.log(format!(
                "Files changed while saving {} (first difference: {})",
                kind.word(),
                again.first_difference(m).unwrap_or_default()
            ));
            return Err(SnapError::Refused(
                "Files changed while saving. Close the game and try again.".into(),
            ));
        }
        for s in &m.skipped {
            self.log(format!("Skipped a link or special file while saving: {s}"));
        }
        Ok(info)
    }

    pub(crate) fn commit(
        &self,
        vc: &VariantConfig,
        kind: Kind,
        id: &str,
        info: &archive::ArchiveInfo,
        meta: Meta,
    ) -> Result<SnapshotDesc> {
        let store = self.store(vc)?;
        store.commit_archive(kind, id)?;
        let d = self.make_desc(vc, kind, id, id, info, meta)?;
        store.write_desc(&d)?;
        Ok(d)
    }

    /// Archives the live folder as a new snapshot.
    pub(crate) fn publish_new(
        &mut self,
        vc: &VariantConfig,
        l: &Listing,
        kind: Kind,
        m: &Manifest,
        meta: Meta,
    ) -> Result<SnapshotDesc> {
        let id = self.next_id(l)?;
        let info = self.stage(vc, kind, &id, m)?;
        self.commit(vc, kind, &id, &info, meta)
    }

    /// A new snapshot that points at an existing archive (nothing is copied).
    pub(crate) fn publish_ref(
        &mut self,
        vc: &VariantConfig,
        l: &Listing,
        src: &SnapshotDesc,
        meta: Meta,
    ) -> Result<SnapshotDesc> {
        let id = self.next_id(l)?;
        let info = archive::ArchiveInfo {
            size: src.size,
            sha256: src.sha256.clone(),
            files: src.files,
            bytes: src.bytes,
        };
        let d = self.make_desc(vc, src.kind, &id, &src.archive, &info, meta)?;
        // Touch the source so another computer's prune keeps it while this reference travels.
        let store = self.store(vc)?;
        let mut touched = src.clone();
        touched.referenced_unix_ms = Some(self.now());
        store.touch_desc(&touched)?;
        store.write_desc(&d)?;
        Ok(d)
    }

    pub(crate) fn save_manifest(&self, vc: &VariantConfig, kind: Kind, m: &Manifest) -> Result<()> {
        manifest::save(&state::manifest_path(&self.state_dir, &vc.folder, kind), m)
    }

    pub(crate) fn set_base(
        &mut self,
        vc: &VariantConfig,
        kind: Kind,
        base: Option<BaseRef>,
        m: Option<&Manifest>,
    ) -> Result<()> {
        let mut s = self.vstate(&vc.folder);
        match kind {
            Kind::Addons => s.addons_base = base,
            Kind::Settings => s.settings_base = base,
        }
        if let Some(m) = m {
            self.save_manifest(vc, kind, m)?;
            s.last_sync_unix_ms = self.now();
        }
        self.set_vstate(&vc.folder, s)
    }

    /// Publishes this computer's current settings as a kept-aside copy (never current).
    pub(crate) fn publish_aside(
        &mut self,
        vc: &VariantConfig,
        l: &Listing,
        role: Role,
        m: &Manifest,
        addons: Option<String>,
        conflict_with: Option<String>,
    ) -> Result<SnapshotDesc> {
        let s = self.vstate(&vc.folder);
        let d = self.publish_new(
            vc,
            l,
            Kind::Settings,
            m,
            Meta {
                role,
                parent: s.settings_base.as_ref().map(|b| b.id.clone()),
                addons,
                conflict_with,
                ..Meta::normal()
            },
        )?;
        Ok(d)
    }

    pub(crate) fn set_activity(&mut self, folder: &str, a: Activity) {
        if let Some(v) = self.views.get_mut(folder) {
            v.activity = a;
        }
        self.publish_status();
    }

    fn set_running(&self, what: Option<String>) {
        *self.hub.running.lock().unwrap() = what;
    }

    /// Runs `f` as a named operation so `stop` can say what it waits for.
    pub(crate) fn operation<T>(
        &mut self,
        what: &str,
        folder: &str,
        f: impl FnOnce(&mut Engine) -> Result<T>,
    ) -> Result<T> {
        self.ensure_alive()?;
        self.begin_op();
        self.set_running(Some(what.to_string()));
        let r = f(self);
        self.set_running(None);
        self.set_activity(folder, Activity::Idle);
        if let Some(c) = self.cache.get_mut(folder) {
            c.dirty = true;
            c.fail = None;
        }
        match &r {
            Err(SnapError::Cancelled) => self.log(format!("{what}: cancelled")),
            Err(e) => {
                self.log(format!("{what}: failed: {e}"));
                if let Some(v) = self.views.get_mut(folder) {
                    v.last_error = Some(e.to_string());
                }
            }
            Ok(_) => {
                if let Some(v) = self.views.get_mut(folder) {
                    v.last_error = None;
                    v.prompt = None;
                }
            }
        }
        self.publish_status();
        r
    }

    // ---- apply -------------------------------------------------------------------------

    /// Applies the group's current add-ons and/or settings to the live folders: verify the
    /// hash, extract to staging, check the game is still closed, swap with a local backup.
    /// Any failure leaves the live folders as they were.
    pub(crate) fn apply(
        &mut self,
        vc: &VariantConfig,
        l: &Listing,
        a: Option<&Listed>,
        s: Option<&Listed>,
        preserve_settings: bool,
    ) -> Result<()> {
        self.require_closed(vc)?;
        self.recover_swaps(vc)?;
        let folder = vc.folder.clone();
        let store = self.store(vc)?;
        let mut targets: Vec<&Listed> = Vec::new();
        targets.extend(a);
        targets.extend(s);
        if targets.is_empty() {
            return Ok(());
        }
        for t in &targets {
            let p = store.archive_path(t.desc.kind, &t.desc.archive);
            // A file that changed since it failed (Dropbox finished delivering) is checked again.
            let key = std::fs::metadata(&p).map_or_else(
                |_| t.desc.archive.clone(),
                |m| format!("{}|{}|{:?}", t.desc.archive, m.len(), m.modified().ok()),
            );
            if self
                .cache
                .get(&folder)
                .is_some_and(|c| c.bad.contains(&key))
            {
                return Err(SnapError::Corrupt(format!(
                    "The {} did not pass its check earlier and was not applied.",
                    self.name_of(&t.desc)
                )));
            }
            self.set_activity(&folder, Activity::Verifying);
            let mut tick = self.ticker(&folder, t.desc.kind, Phase::Verifying);
            let h = archive::hash_file(&p, &self.hub.cancel, &mut tick)?;
            if h != t.desc.sha256 {
                if let Some(c) = self.cache.get_mut(&folder) {
                    c.bad.insert(key);
                }
                return Err(SnapError::Corrupt(format!(
                    "The {} does not match its check value; nothing was applied.",
                    self.name_of(&t.desc)
                )));
            }
        }

        if preserve_settings && s.is_some() {
            let (dirty, m) = self.changed(vc, Kind::Settings)?;
            if dirty && m.files() > 0 {
                let link = self.vstate(&folder).addons_base.map(|b| b.id);
                let d = self.publish_aside(vc, l, Role::Preserved, &m, link, None)?;
                self.log(format!(
                    "Kept this computer's unshared settings in the group's history as {}",
                    self.name_of(&d)
                ));
            }
        }

        let op = format!(
            "{}-{}",
            crate::util::compact_utc(self.now() / 1000),
            random_hex(2)
        );
        let work = vc.work_dir();
        self.require_space(
            &work,
            targets.iter().map(|t| t.desc.bytes).sum::<u64>(),
            "applying the group's state",
        )?;
        let staging = work.join(format!("staging-{op}"));
        clean_staging(&work);
        let result = self.extract_all(vc, &store, &targets, &staging);
        if let Err(e) = result {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(e);
        }

        if self.hub.cancel.load(Ordering::Relaxed) {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(SnapError::Cancelled);
        }
        self.set_activity(&folder, Activity::Swapping);
        if !self.gate.state(&vc.dir()).closed() {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(SnapError::WowRunning);
        }
        let backups = work.join("backups");
        std::fs::create_dir_all(&backups).map_err(|e| io_at(&backups, &e))?;
        let mut entries: Vec<state::SwapEntry> = Vec::new();
        for t in &targets {
            let kind = t.desc.kind;
            let live = vc.live_dir(kind);
            let had_live = std::fs::symlink_metadata(&live).is_ok();
            let saved_manifest = state::backup_manifest_path(&self.state_dir, &folder, &op, kind);
            let live_manifest = state::manifest_path(&self.state_dir, &folder, kind);
            if had_live {
                let _ = std::fs::copy(&live_manifest, &saved_manifest);
            }
            let expected_path = state::expected_manifest_path(&self.state_dir, &folder, &op, kind);
            let expected_manifest = manifest::walk(&staging.join(kind.dir()), filter_of(kind))
                .ok()
                .and_then(|m| manifest::save(&expected_path, &m).ok())
                .map(|()| expected_path);
            entries.push(state::SwapEntry {
                kind,
                live,
                displaced: backups.join(format!("{op}-{}", kind.dir())),
                source: staging.join(kind.dir()),
                had_live,
                live_manifest,
                saved_manifest,
                expected_manifest,
            });
        }
        let journal = state::SwapJournal {
            op: op.clone(),
            undo: false,
            entries,
            targets: targets
                .iter()
                .map(|t| state::SwapTarget {
                    kind: t.desc.kind,
                    id: t.desc.id.clone(),
                    archive: t.desc.archive.clone(),
                })
                .collect(),
        };
        let swapped = match self.swap_and_record(vc, &targets, &journal, &staging, &work) {
            Ok(()) => return Ok(()),
            Err(e) => e,
        };
        if !self.crashed {
            if self.rollback_swap(vc, &journal).is_ok() {
                state::remove_swap_journal(&self.state_dir, &folder);
            }
            let _ = std::fs::remove_dir_all(&staging);
        }
        Err(swapped)
    }

    fn swap_and_record(
        &mut self,
        vc: &VariantConfig,
        targets: &[&Listed],
        journal: &state::SwapJournal,
        staging: &Path,
        work: &Path,
    ) -> Result<()> {
        let folder = vc.folder.clone();
        let op = journal.op.clone();
        let _ = work;
        self.ensure_alive()?;
        state::save_swap_journal(&self.state_dir, &folder, journal)?;
        self.crash_point()?;
        for en in &journal.entries {
            if en.had_live {
                rename_retry(&en.live, &en.displaced)?;
                self.crash_point()?;
            } else if let Some(p) = en.live.parent() {
                std::fs::create_dir_all(p).map_err(|e| io_at(p, &e))?;
            }
            rename_retry(&en.source, &en.live)?;
            self.crash_point()?;
        }
        let _ = std::fs::remove_dir_all(staging);
        self.crash_point()?;

        // The swap is done; record it.
        let mut vs = self.vstate(&folder);
        let unix_ms = self.now();
        vs.last_sync_unix_ms = unix_ms;
        for en in &journal.entries {
            let kind = en.kind;
            let prev = match kind {
                Kind::Addons => vs.addons_base.clone(),
                Kind::Settings => vs.settings_base.clone(),
            };
            if en.had_live {
                vs.backups.push(Backup {
                    op: op.clone(),
                    kind,
                    unix_ms,
                    prev_base: prev,
                });
            }
        }
        for t in targets {
            let kind = t.desc.kind;
            let base = BaseRef {
                id: t.desc.id.clone(),
                archive: t.desc.archive.clone(),
            };
            let m = self.walk(vc, kind)?;
            self.save_manifest(vc, kind, &m)?;
            match kind {
                Kind::Addons => {
                    vs.addons_base = Some(base);
                    vs.declined_addons = None;
                }
                Kind::Settings => {
                    vs.settings_base = Some(base);
                    vs.declined_settings = None;
                }
            }
            self.log(format!(
                "Applied {}: {} files, {}",
                self.name_of(&t.desc),
                t.desc.files,
                human_bytes(t.desc.bytes)
            ));
        }
        self.crash_point()?;
        self.set_vstate(&folder, vs.clone())?;
        self.crash_point()?;
        state::remove_swap_journal(&self.state_dir, &folder);
        drop_expected(journal);
        self.trim_backups(vc, &mut vs);
        let _ = self.set_vstate(&folder, vs);
        if let Some(c) = self.cache.get_mut(&folder) {
            c.a_changed = false;
            c.s_changed = false;
        }
        Ok(())
    }

    fn extract_all(
        &mut self,
        vc: &VariantConfig,
        store: &Store,
        targets: &[&Listed],
        staging: &Path,
    ) -> Result<()> {
        for t in targets {
            let kind = t.desc.kind;
            self.set_activity(&vc.folder, Activity::Extracting);
            let dest = staging.join(kind.dir());
            let mut tick = self.ticker(&vc.folder, kind, Phase::Extracting);
            let p = store.archive_path(kind, &t.desc.archive);
            let x = archive::extract_verified(
                &p,
                &dest,
                Limits {
                    files: t.desc.files,
                    bytes: t.desc.bytes,
                },
                filter_of(kind),
                Some(&t.desc.sha256),
                &self.hub.cancel,
                &mut tick,
            )?;
            if x.files != t.desc.files {
                return Err(SnapError::Corrupt(format!(
                    "The {} snapshot holds {} files but says {}; nothing was applied.",
                    kind.word(),
                    x.files,
                    t.desc.files
                )));
            }
            if kind == Kind::Settings {
                carry_excluded(&vc.live_dir(kind), &dest)?;
            }
        }
        Ok(())
    }

    pub(crate) fn trim_backups(&self, vc: &VariantConfig, vs: &mut VState) {
        for kind in [Kind::Addons, Kind::Settings] {
            let of_kind: Vec<Backup> = vs
                .backups
                .iter()
                .filter(|b| b.kind == kind)
                .cloned()
                .collect();
            if of_kind.len() > KEEP_BACKUPS {
                for old in &of_kind[..of_kind.len() - KEEP_BACKUPS] {
                    let dir =
                        vc.work_dir()
                            .join("backups")
                            .join(format!("{}-{}", old.op, kind.dir()));
                    let _ = std::fs::remove_dir_all(dir);
                    let _ = std::fs::remove_file(state::backup_manifest_path(
                        &self.state_dir,
                        &vc.folder,
                        &old.op,
                        kind,
                    ));
                    vs.backups.retain(|b| !(b.kind == kind && b.op == old.op));
                }
            }
        }
    }
}

/// Removes the expected-content records of a finished or undone swap.
pub(crate) fn drop_expected(j: &state::SwapJournal) {
    for en in &j.entries {
        if let Some(p) = &en.expected_manifest {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Removes staging folders left by an interrupted apply.
pub(crate) fn clean_staging(work: &Path) {
    if let Ok(rd) = std::fs::read_dir(work) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with("staging-") || n.starts_with("discard-") {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
}

/// Settings keep their local backups and server caches: copy the live files that are not part of
/// a snapshot into the freshly extracted folder.
fn carry_excluded(live: &Path, staged: &Path) -> Result<()> {
    fn go(live: &Path, staged: &Path) -> Result<()> {
        let Ok(rd) = std::fs::read_dir(live) else {
            return Ok(());
        };
        for e in rd.flatten() {
            let ft = match e.file_type() {
                Ok(t) => t,
                Err(_) => continue,
            };
            let name = e.file_name();
            let target = staged.join(&name);
            if ft.is_dir() {
                if target.is_dir() {
                    go(&e.path(), &target)?;
                } else if !target.exists() {
                    let mut any = false;
                    carry_dir_excluded(&e.path(), &target, &mut any)?;
                }
            } else if ft.is_file() && Filter::Settings.excludes(&name.to_string_lossy()) {
                std::fs::copy(e.path(), &target).map_err(|er| io_at(&target, &er))?;
            }
        }
        Ok(())
    }
    go(live, staged)
}

fn carry_dir_excluded(live: &Path, target: &Path, any: &mut bool) -> Result<()> {
    let Ok(rd) = std::fs::read_dir(live) else {
        return Ok(());
    };
    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        let name = e.file_name();
        if ft.is_dir() {
            carry_dir_excluded(&e.path(), &target.join(&name), any)?;
        } else if ft.is_file() && Filter::Settings.excludes(&name.to_string_lossy()) {
            std::fs::create_dir_all(target).map_err(|er| io_at(target, &er))?;
            std::fs::copy(e.path(), target.join(&name)).map_err(|er| io_at(target, &er))?;
            *any = true;
        }
    }
    Ok(())
}

pub use short as short_id;
pub use top_folders as top_folder_count;
