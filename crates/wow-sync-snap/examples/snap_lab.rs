//! Owner-size measurement driver: two computers, one lab "Dropbox", all under one lab folder.
//!
//! `cargo run --release -p wow-sync-snap --example snap_lab -- <lab dir> <AddOns source> <Account source>`
//!
//! The sources are only read (copied with robocopy /E into the lab); nothing outside the lab folder is written.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use wow_sync_adapters::sysinfo::process_private_mib;
use wow_sync_adapters::testkit::SyntheticInstall;
use wow_sync_snap::engine::{Engine, Hub};
use wow_sync_snap::{EnrollRequest, GroupChoice, Setup, SystemGate};

const FOLDER: &str = "_forever_";
static EVENTS: AtomicU64 = AtomicU64::new(0);

fn robocopy(src: &Path, dst: &Path) {
    let st = Command::new("robocopy")
        .arg(src)
        .arg(dst)
        .args([
            "/E", "/R:1", "/W:1", "/NFL", "/NDL", "/NJH", "/NJS", "/NP", "/MT:16",
        ])
        .status()
        .expect("robocopy");
    assert!(st.code().unwrap_or(99) < 8, "robocopy failed: {st:?}");
}

fn dir_bytes(p: &Path) -> u64 {
    let mut n = 0;
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            let q = e.path();
            if q.is_dir() {
                n += dir_bytes(&q);
            } else if let Ok(m) = e.metadata() {
                n += m.len();
            }
        }
    }
    n
}

fn measure<T>(label: &str, f: impl FnOnce() -> T) -> T {
    let peak = Arc::new(AtomicU64::new(process_private_mib().unwrap_or(0)));
    let stop = Arc::new(AtomicBool::new(false));
    let (p2, s2) = (peak.clone(), stop.clone());
    let sampler = std::thread::spawn(move || {
        while !s2.load(Ordering::SeqCst) {
            if let Some(m) = process_private_mib() {
                p2.fetch_max(m, Ordering::SeqCst);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    let t = Instant::now();
    let events_before = EVENTS.load(Ordering::Relaxed);
    let r = f();
    let el = t.elapsed();
    stop.store(true, Ordering::SeqCst);
    sampler.join().unwrap();
    println!(
        "MEASURE {label}: {:.3} s, peak private {} MiB, {} progress events",
        el.as_secs_f64(),
        peak.load(Ordering::SeqCst),
        EVENTS.load(Ordering::Relaxed) - events_before
    );
    r
}

fn pc(lab: &Path, dropbox: &Path, name: &str, group: GroupChoice) -> (Engine, SyntheticInstall) {
    let inst = SyntheticInstall::with_product(lab, &format!("{name}-wow"), FOLDER, "wowf");
    let state = lab.join(format!("{name}-state"));
    Setup::open(&state)
        .unwrap()
        .enroll(EnrollRequest {
            dropbox: dropbox.to_path_buf(),
            install_root: inst.root.clone(),
            folder: FOLDER.to_string(),
            group,
            computer_name: name.to_string(),
            confirmation: None,
        })
        .unwrap();
    let t0 = Instant::now();
    let last = std::sync::Mutex::new((Instant::now(), String::new()));
    let hub = Hub::new(
        Arc::new(move |s| println!("  [{:7.1}s] log: {s}", t0.elapsed().as_secs_f64())),
        Arc::new(move |p| {
            EVENTS.fetch_add(1, Ordering::Relaxed);
            let key = format!("{:?}/{:?}", p.kind, p.phase);
            let mut l = last.lock().unwrap();
            if l.1 != key || l.0.elapsed() >= Duration::from_secs(10) {
                *l = (Instant::now(), key.clone());
                println!(
                    "  [{:7.1}s] progress: {key} {}/{} bytes, {}/{} files",
                    t0.elapsed().as_secs_f64(),
                    p.done,
                    p.total,
                    p.files_done,
                    p.files_total
                );
            }
        }),
    );
    let clock = Arc::new(|| {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
    });
    let eng = Engine::open(&state, hub, Arc::new(SystemGate), clock).unwrap();
    (eng, inst)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    assert_eq!(
        args.len(),
        3,
        "usage: <lab dir> <AddOns source> <Account source>"
    );
    let lab = PathBuf::from(&args[0]);
    std::fs::create_dir_all(&lab).unwrap();
    let dropbox = lab.join("Dropbox");
    std::fs::create_dir_all(&dropbox).unwrap();

    let (mut a, ia) = pc(&lab, &dropbox, "A", GroupChoice::New { name: "lab".into() });
    let (mut b, ib) = pc(
        &lab,
        &dropbox,
        "B",
        GroupChoice::Join {
            group: "lab".into(),
        },
    );
    if dir_bytes(&ia.addons) < 1_000_000 {
        println!("copying sources into the lab");
        robocopy(Path::new(&args[1]), &ia.addons);
        robocopy(
            Path::new(&args[2]),
            &ia.variant_dir.join("WTF").join("Account"),
        );
    }
    println!(
        "lab add-ons {} bytes, settings {} bytes",
        dir_bytes(&ia.addons),
        dir_bytes(&ia.variant_dir.join("WTF").join("Account"))
    );

    measure("A first look (walk everything)", || {
        a.check_now();
        a.tick();
    });
    println!(
        "A status: {:?}",
        a.status().variant(FOLDER).map(|v| v.headline.clone())
    );
    let report = measure("A Save add-ons", || a.save_addons(FOLDER).unwrap());
    println!("save report: {report:?}");
    measure("A settings publish (check + tick)", || {
        a.check_now();
        a.tick();
        a.tick();
    });
    println!(
        "group folder after publishing: {} bytes",
        dir_bytes(&dropbox)
    );
    measure("B full apply (add-ons + settings)", || {
        for _ in 0..3 {
            b.check_now();
            b.tick();
        }
    });
    println!(
        "B add-ons {} bytes, settings {} bytes",
        dir_bytes(&ib.addons),
        dir_bytes(&ib.variant_dir.join("WTF").join("Account"))
    );
    let extra = ia.addons.join("ZZ_LabAddon");
    std::fs::create_dir_all(&extra).unwrap();
    std::fs::write(extra.join("ZZ_LabAddon.toc"), "## Title: lab\n").unwrap();
    std::fs::write(extra.join("core.lua"), "-- lab\n").unwrap();
    measure("A second Save add-ons (files already read once)", || {
        a.check_now();
        a.tick();
        a.save_addons(FOLDER).unwrap()
    });
    measure("B second full apply (replaces add-ons)", || {
        for _ in 0..3 {
            b.check_now();
            b.tick();
        }
    });
    println!(
        "B has the new add-on: {}",
        ib.addons.join("ZZ_LabAddon").join("core.lua").exists()
    );
    for i in 0..3 {
        measure(&format!("A quiet check #{i}"), || a.tick());
        measure(&format!("A forced quiet check #{i}"), || {
            a.check_now();
            a.tick();
        });
        measure(&format!("B forced quiet check #{i}"), || {
            b.check_now();
            b.tick();
        });
    }
}
