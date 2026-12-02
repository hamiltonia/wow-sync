#![allow(dead_code)]
//! Two (or more) computers sharing one synthetic Dropbox, all inside a temp folder.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime};
use wow_sync_adapters::testkit::{set_mtime, SyntheticInstall, TempDir};
use wow_sync_snap::engine::{Engine, Hub};
use wow_sync_snap::store::{Listing, Store};
use wow_sync_snap::{
    Activity, EnrollRequest, GroupChoice, Kind, ProgressEvent, Setup, WowGate, WowState,
};

pub const FOLDER: &str = "_forever_";

pub struct TestGate {
    running: std::sync::atomic::AtomicBool,
    start_after: AtomicI64,
}

impl TestGate {
    pub fn new() -> Arc<TestGate> {
        Arc::new(TestGate {
            running: false.into(),
            start_after: AtomicI64::new(-1),
        })
    }
    pub fn set_running(&self, r: bool) {
        self.running.store(r, Ordering::SeqCst);
        self.start_after.store(-1, Ordering::SeqCst);
    }
    /// WoW "starts" on the call after `k` more calls.
    pub fn start_after_calls(&self, k: i64) {
        self.running.store(false, Ordering::SeqCst);
        self.start_after.store(k, Ordering::SeqCst);
    }
}

impl WowGate for TestGate {
    fn state(&self, _dir: &Path) -> WowState {
        let n = self.start_after.load(Ordering::SeqCst);
        if n == 0 {
            self.running.store(true, Ordering::SeqCst);
        } else if n > 0 {
            self.start_after.store(n - 1, Ordering::SeqCst);
        }
        if self.running.load(Ordering::SeqCst) {
            WowState::Running
        } else {
            WowState::Closed
        }
    }
}

pub struct World {
    pub tmp: TempDir,
    pub dropbox: PathBuf,
    pub clock: Arc<AtomicI64>,
    mtime: AtomicI64,
}

pub struct Pc {
    pub name: String,
    pub eng: Engine,
    pub inst: SyntheticInstall,
    pub gate: Arc<TestGate>,
    pub state_dir: PathBuf,
    pub clock: Arc<AtomicI64>,
    pub progress: Arc<AtomicUsize>,
    /// Every progress event with the activity the status showed at that moment.
    pub events: Arc<Mutex<Vec<(ProgressEvent, Activity)>>>,
    pub logs: Arc<Mutex<Vec<String>>>,
    pub dropbox: PathBuf,
}

impl World {
    pub fn new() -> World {
        let tmp = TempDir::new();
        let dropbox = tmp.join("Dropbox");
        std::fs::create_dir_all(&dropbox).unwrap();
        World {
            tmp,
            dropbox,
            clock: Arc::new(AtomicI64::new(1_800_000_000_000)),
            mtime: AtomicI64::new(1_700_000_000),
        }
    }

    pub fn next_mtime(&self) -> SystemTime {
        let s = self.mtime.fetch_add(7, Ordering::SeqCst);
        SystemTime::UNIX_EPOCH + Duration::from_secs(s as u64)
    }

    /// Writes a file with a fresh modification time (the engine compares size and time).
    pub fn put(&self, path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
        set_mtime(path, self.next_mtime());
    }

    pub fn pc(&self, name: &str, group: GroupChoice) -> Pc {
        self.pc_with(name, group, "_forever_", "wowf")
    }

    pub fn pc_with(&self, name: &str, group: GroupChoice, folder: &str, product: &str) -> Pc {
        let inst = SyntheticInstall::with_product(
            self.tmp.path(),
            &format!("{name}-wow"),
            folder,
            product,
        );
        let state_dir = self.tmp.join(&format!("{name}-state"));
        let setup = Setup::open(&state_dir).unwrap();
        setup
            .enroll(EnrollRequest {
                dropbox: self.dropbox.clone(),
                install_root: inst.root.clone(),
                folder: folder.to_string(),
                group,
                computer_name: name.to_string(),
                confirmation: None,
            })
            .unwrap();
        self.open_pc(name, inst, state_dir)
    }

    pub fn open_pc(&self, name: &str, inst: SyntheticInstall, state_dir: PathBuf) -> Pc {
        let gate = TestGate::new();
        let progress = Arc::new(AtomicUsize::new(0));
        let logs = Arc::new(Mutex::new(Vec::new()));
        let events = Arc::new(Mutex::new(Vec::new()));
        let p2 = progress.clone();
        let l2 = logs.clone();
        let e2 = events.clone();
        let hub_cell: Arc<OnceLock<Arc<Hub>>> = Arc::new(OnceLock::new());
        let h2 = hub_cell.clone();
        let hub = Hub::new(
            Arc::new(move |s| l2.lock().unwrap().push(s.to_string())),
            Arc::new(move |e| {
                p2.fetch_add(1, Ordering::SeqCst);
                let activity = h2
                    .get()
                    .and_then(|h| {
                        h.status
                            .lock()
                            .unwrap()
                            .variant(&e.variant)
                            .map(|v| v.activity)
                    })
                    .unwrap_or_default();
                e2.lock().unwrap().push((e.clone(), activity));
            }),
        );
        let _ = hub_cell.set(hub.clone());
        let clock = self.clock.clone();
        let eng = Engine::open(
            &state_dir,
            hub,
            gate.clone(),
            Arc::new(move || clock.load(Ordering::SeqCst)),
        )
        .unwrap();
        Pc {
            name: name.to_string(),
            eng,
            inst,
            gate,
            state_dir,
            clock: self.clock.clone(),
            progress,
            events,
            logs,
            dropbox: self.dropbox.clone(),
        }
    }

    pub fn advance(&self, ms: i64) {
        self.clock.fetch_add(ms, Ordering::SeqCst);
    }
}

impl Pc {
    pub fn addons(&self) -> PathBuf {
        self.inst.addons.clone()
    }
    pub fn settings(&self) -> PathBuf {
        self.inst.variant_dir.join("WTF").join("Account")
    }
    pub fn config_wtf(&self) -> PathBuf {
        self.inst.variant_dir.join("WTF").join("Config.wtf")
    }

    /// Looks at everything and acts, repeatedly until nothing more happens.
    pub fn sync(&mut self) {
        for _ in 0..4 {
            self.eng.check_now();
            self.eng.tick();
        }
    }

    pub fn status(&self) -> wow_sync_snap::VariantStatus {
        self.eng
            .status()
            .variant(FOLDER)
            .cloned()
            .expect("variant status")
    }

    pub fn group_dir(&self) -> PathBuf {
        self.eng.config().unwrap().group_dir()
    }

    pub fn listing(&self) -> Listing {
        Store::new(&self.group_dir(), FOLDER)
            .list(self.clock.load(Ordering::SeqCst))
            .unwrap()
    }

    pub fn current_ids(&self) -> (Option<String>, Option<String>) {
        let l = self.listing();
        let (a, s) = l.current();
        (a.map(|x| x.desc.id.clone()), s.map(|x| x.desc.id.clone()))
    }

    pub fn log_text(&self) -> String {
        self.logs.lock().unwrap().join("\n")
    }

    pub fn write_addon(&self, w: &World, name: &str, body: &str) {
        let dir = self.addons().join(name);
        w.put(
            &dir.join(format!("{name}.toc")),
            format!("## Title: {name}\n").as_bytes(),
        );
        w.put(&dir.join("core.lua"), body.as_bytes());
    }

    pub fn write_setting(&self, w: &World, file: &str, body: &str) {
        w.put(
            &self
                .settings()
                .join("ACC")
                .join("SavedVariables")
                .join(file),
            body.as_bytes(),
        );
    }
}

pub fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, p: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        let Ok(rd) = std::fs::read_dir(p) else { return };
        for e in rd.flatten() {
            let q = e.path();
            let rel = q
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if q.is_dir() {
                out.insert(format!("{rel}/"), Vec::new());
                walk(base, &q, out);
            } else {
                out.insert(rel, std::fs::read(&q).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// (relative path, size, mtime) for everything under a folder: detects any write.
pub fn fingerprint(dir: &Path) -> Vec<(String, u64, SystemTime)> {
    fn walk(base: &Path, p: &Path, out: &mut Vec<(String, u64, SystemTime)>) {
        let Ok(rd) = std::fs::read_dir(p) else { return };
        for e in rd.flatten() {
            let q = e.path();
            let m = std::fs::metadata(&q).unwrap();
            out.push((
                q.strip_prefix(base).unwrap().to_string_lossy().to_string(),
                m.len(),
                m.modified().unwrap(),
            ));
            if q.is_dir() {
                walk(base, &q, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

pub fn kind_ids(l: &Listing, kind: Kind) -> Vec<String> {
    l.of(kind).iter().map(|x| x.desc.id.clone()).collect()
}

pub fn new_group(name: &str) -> GroupChoice {
    GroupChoice::New {
        name: name.to_string(),
    }
}

pub fn join(name: &str) -> GroupChoice {
    GroupChoice::Join {
        group: name.to_string(),
    }
}
