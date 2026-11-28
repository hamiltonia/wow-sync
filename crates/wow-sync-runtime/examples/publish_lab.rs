//! Publish lab (run 012): times computer A's first publish, a pass with no change, one small
//! change and a ~40-add-on change, then computer B's first apply, on an owner-size copy.
//!
//!   publish_lab <lab dir>
//!
//! `<lab dir>` holds `WoW\` (computer A's install with `.build.info` and
//! `_forever_\Interface\AddOns`), and gets `WoWB\`, `provider\`, `stateA\` and `stateB\`. Point it
//! only at a lab copy: it appends lines to lab add-on files and writes the provider and states.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use wow_sync_adapters::provider::{OBJECTS_REREAD, OBJECT_BYTES_REREAD};
use wow_sync_runtime::core::plan::Activity;
use wow_sync_runtime::{
    EnrollRequest, HashCache, JoinChoice, ScanCtl, ScriptedActivity, ServiceConfig, SliceService,
};

fn service(
    lab: &Path,
    wow: &str,
    state: &str,
    name: &str,
) -> (SliceService, std::sync::Arc<HashCache>) {
    let cfg = ServiceConfig {
        install_root: lab.join(wow),
        variant_folder: "_forever_".into(),
        shared_root: lab.join("provider"),
        state_dir: lab.join(state),
        display_name: name.into(),
        app_version: "0.0.0-lab".into(),
        recent_ms: 2000,
    };
    std::fs::create_dir_all(&cfg.shared_root).unwrap();
    std::fs::create_dir_all(&cfg.state_dir).unwrap();
    let (src, _act) = ScriptedActivity::new(Activity::NotRunning);
    let mut svc = SliceService::with_activity(cfg.clone(), Box::new(src)).unwrap();
    let cache = HashCache::open(&cfg.state_dir, "publish-lab");
    svc.set_read_ctl(ScanCtl {
        cache: Some(cache.clone()),
        ..ScanCtl::default()
    });
    (svc, cache)
}

fn timed(label: &str, svc: &mut SliceService) {
    let (r0, b0) = (
        OBJECTS_REREAD.load(Relaxed),
        OBJECT_BYTES_REREAD.load(Relaxed),
    );
    let t = Instant::now();
    let rep = svc.sync_once().unwrap();
    println!(
        "{label}: {} ms, provider objects reread={} ({} MiB) published={:?} note={:?}",
        t.elapsed().as_millis(),
        OBJECTS_REREAD.load(Relaxed) - r0,
        (OBJECT_BYTES_REREAD.load(Relaxed) - b0) >> 20,
        rep.published,
        rep.publish_note,
    );
}

fn addons(lab: &Path) -> PathBuf {
    lab.join("WoW/_forever_/Interface/AddOns")
}

fn touch_files(dir: &Path, n: usize, tag: &str) {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "lua" || x == "toc"))
        .collect();
    files.sort();
    for f in files.into_iter().take(n) {
        let mut b = std::fs::read(&f).unwrap();
        b.extend_from_slice(format!("\n-- lab {tag}\n").as_bytes());
        std::fs::write(&f, b).unwrap();
    }
}

fn main() {
    let lab = PathBuf::from(std::env::args().nth(1).expect("lab dir"));
    if std::env::args().nth(2).as_deref() == Some("restart") {
        // A fresh process against the lab left by an earlier full run: what a restart costs.
        let (mut a, _ca) = service(&lab, "WoW", "stateA", "LAB-A");
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(addons(&lab))
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        timed("A after restart, nothing changed", &mut a);
        touch_files(&dirs[2], 1, &format!("restart{}", std::process::id()));
        std::thread::sleep(Duration::from_millis(2600));
        timed("A after restart, one add-on changed", &mut a);
        return;
    }
    let (mut a, _ca) = service(&lab, "WoW", "stateA", "LAB-A");
    let p = a.inspect();
    let gid = a
        .enroll(&EnrollRequest {
            join: JoinChoice::New {
                name: "PublishLab".into(),
            },
            identity_confirmed: true,
            scope_confirmed: true,
            digest: p.digest,
            display_name: "LAB-A".into(),
        })
        .unwrap();
    timed("A first publish", &mut a);
    timed("A no change", &mut a);

    let mut dirs: Vec<PathBuf> = std::fs::read_dir(addons(&lab))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && !p
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("Blizzard_")
        })
        .collect();
    dirs.sort();
    touch_files(&dirs[0], 1, "one");
    std::thread::sleep(Duration::from_millis(2600));
    timed("A one small add-on changed", &mut a);

    for (i, d) in dirs.iter().skip(1).take(40).enumerate() {
        touch_files(d, 3, &format!("many{i}"));
    }
    std::thread::sleep(Duration::from_millis(2600));
    timed("A 40 add-ons changed", &mut a);
    timed("A no change again", &mut a);

    let b_addons = lab.join("WoWB/_forever_/Interface/AddOns");
    std::fs::create_dir_all(&b_addons).unwrap();
    for (from, to) in [
        (".build.info", ".build.info"),
        ("_forever_/.flavor.info", "_forever_/.flavor.info"),
    ] {
        std::fs::copy(lab.join("WoW").join(from), lab.join("WoWB").join(to)).unwrap();
    }
    let (mut b, _cb) = service(&lab, "WoWB", "stateB", "LAB-B");
    let p = b.inspect();
    b.enroll(&EnrollRequest {
        join: JoinChoice::Existing(gid),
        identity_confirmed: true,
        scope_confirmed: true,
        digest: p.digest,
        display_name: "LAB-B".into(),
    })
    .unwrap();
    timed("B first apply", &mut b);
    timed("B next pass", &mut b);
}
