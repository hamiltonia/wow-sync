//! Matched timing driver (run 012): computer A's first publish, a pass with no change, and
//! computer B's first apply, each as a whole pass. Uses only API that exists in v0.4.0 and later,
//! so the same file builds in both trees.
//!
//!   bench_lab <lab dir>
//!
//! `<lab dir>` holds `WoW\` (computer A's install: `.build.info` and
//! `_forever_\Interface\AddOns`). It deletes and recreates `WoWB\`, `provider\`, `stateA\` and
//! `stateB\` inside the lab. Point it only at a lab copy.

use std::path::{Path, PathBuf};
use std::time::Instant;
use wow_sync_runtime::core::plan::Activity;
use wow_sync_runtime::{
    EnrollRequest, HashCache, JoinChoice, ScanCtl, ScriptedActivity, ServiceConfig, SliceService,
};

fn service(lab: &Path, wow: &str, state: &str, name: &str) -> SliceService {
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
    let cache = HashCache::open(&cfg.state_dir, "bench-lab");
    svc.set_read_ctl(ScanCtl {
        cache: Some(cache),
        ..ScanCtl::default()
    });
    svc
}

fn timed(label: &str, svc: &mut SliceService) {
    let t = Instant::now();
    let rep = svc.sync_once().unwrap();
    println!(
        "{label}: {} ms published={:?} note={:?}",
        t.elapsed().as_millis(),
        rep.published,
        rep.publish_note
    );
}

fn main() {
    let lab = PathBuf::from(std::env::args().nth(1).expect("lab dir"));
    for d in ["WoWB", "provider", "stateA", "stateB"] {
        let _ = std::fs::remove_dir_all(lab.join(d));
    }
    let mut a = service(&lab, "WoW", "stateA", "LAB-A");
    let p = a.inspect();
    let gid = a
        .enroll(&EnrollRequest {
            join: JoinChoice::New {
                name: "BenchLab".into(),
            },
            identity_confirmed: true,
            scope_confirmed: true,
            digest: p.digest,
            display_name: "LAB-A".into(),
        })
        .unwrap();
    timed("A first publish", &mut a);
    timed("A no change", &mut a);

    std::fs::create_dir_all(lab.join("WoWB/_forever_/Interface/AddOns")).unwrap();
    for rel in [".build.info", "_forever_/.flavor.info"] {
        std::fs::copy(lab.join("WoW").join(rel), lab.join("WoWB").join(rel)).unwrap();
    }
    let mut b = service(&lab, "WoWB", "stateB", "LAB-B");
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
}
