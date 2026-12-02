//! Regression tests for the run-013 fourth round (R13-fix4). Synthetic data only.

mod common;
use common::*;
use std::path::Path;
use wow_sync_adapters::testkit::SyntheticInstall;

const GID: &str = "0123456789abcdef0123456789abcdef";

/// What v0.4.1 leaves behind: its shared root is the `WoW Sync` folder inside Dropbox and its
/// data sits one level deeper in `WoWSync\groups\<id>`.
fn v041_shared(w: &World, state: &Path, install: &Path, shared_root: &Path) {
    w.put(
        &shared_root
            .join("WoWSync")
            .join("groups")
            .join(GID)
            .join("group.json"),
        format!("{{\"group_id\":\"{GID}\",\"display_name\":\"Home\"}}").as_bytes(),
    );
    w.put(
        &state.join("enrollment.json"),
        format!(
            "{{\"schema\":\"wowsync.local-enrollment/1\",\"group_id\":\"{GID}\",\"enrollment_id\":\"e1\",\"shared_root\":{},\"install_root\":{},\"variant_folder\":\"_forever_\",\"product\":\"wowf\",\"validation\":{{\"kind\":\"known\",\"product\":\"wowf\",\"folder\":\"_forever_\",\"build_version\":\"1.0.0.1\",\"digest\":\"00\",\"eligible\":true,\"blocked\":false,\"identity_confirmed\":false,\"scope_confirmed\":false}},\"next_seq\":3}}",
            serde_json::to_string(&shared_root.to_string_lossy()).unwrap(),
            serde_json::to_string(&install.to_string_lossy()).unwrap()
        )
        .as_bytes(),
    );
    w.put(
        &state.join("computer.json"),
        b"{\"computer_id\":\"c-old\",\"display_name\":\"Old PC\",\"created_unix_ms\":5}",
    );
}

// ---- item 2: an upgrade must not show setup --------------------------------------------------

#[test]
fn r13fix4_i2_a_v041_enrollment_opens_straight_into_the_enrolled_app() {
    let w = World::new();
    let inst = SyntheticInstall::new_forever(w.tmp.path(), "old");
    let state = w.tmp.join("state");
    v041_shared(&w, &state, &inst.root, &w.dropbox.join("WoW Sync"));
    // The engine is what the running app reads; it is opened with no Setup call first.
    let pc = w.open_pc("Old PC", inst, state.clone());
    let st = pc.eng.status();
    assert!(st.enrolled, "the upgraded computer is not asked to set up");
    assert_eq!(st.upgrade_problem, None);
    assert_eq!(st.group, "Home");
    let c = pc.eng.config().unwrap();
    assert_eq!(
        c.dropbox, w.dropbox,
        "the Dropbox folder, not WoW Sync inside it"
    );
    assert!(
        !w.dropbox.join("WoW Sync").join("WoW Sync").exists(),
        "no doubled folder is made"
    );
    assert!(w.dropbox.join("WoW Sync").join("Home").is_dir());
    assert!(
        wow_sync_snap::setup::v04_summary(&c.dropbox).is_some(),
        "the v0.4 data is still found and can be offered for removal"
    );
}

#[test]
fn r13fix4_i2_an_upgrade_that_cannot_finish_writes_nothing_and_says_why() {
    let w = World::new();
    let inst = SyntheticInstall::new_forever(w.tmp.path(), "old");
    let state = w.tmp.join("state");
    v041_shared(&w, &state, &inst.root, &w.dropbox.join("WoW Sync"));
    w.put(
        &state.join("enrollment.json"),
        b"{\"group_id\":\"x\",\"shared_root\":\"Z:\\\\Dropbox\\\\WoW Sync\"}",
    );
    let before = fingerprint(&w.dropbox);
    let pc = w.open_pc("Old PC", inst, state.clone());
    let st = pc.eng.status();
    assert!(!st.enrolled);
    let why = st.upgrade_problem.expect("the reason is shown");
    assert!(why.contains("game folder"), "{why}");
    assert!(!state.join("snap-config.json").exists());
    assert_eq!(fingerprint(&w.dropbox), before, "nothing was written");
    assert!(pc
        .log_text()
        .contains("Upgrade of the earlier setup failed"));
}

#[test]
fn r13fix4_i2_a_config_written_at_the_doubled_folder_is_redone() {
    let w = World::new();
    let inst = SyntheticInstall::new_forever(w.tmp.path(), "old");
    let state = w.tmp.join("state");
    let shared = w.dropbox.join("WoW Sync");
    v041_shared(&w, &state, &inst.root, &shared);
    // What the earlier build wrote: the shared root used as the Dropbox folder.
    let setup = wow_sync_snap::Setup::open_without_upgrade(&state).unwrap();
    setup
        .enroll(wow_sync_snap::EnrollRequest {
            dropbox: shared.clone(),
            install_root: inst.root.clone(),
            folder: FOLDER.to_string(),
            group: new_group("Home"),
            computer_name: "Old PC".into(),
            confirmation: None,
        })
        .unwrap();
    assert!(shared.join("WoW Sync").join("Home").is_dir());
    let pc = w.open_pc("Old PC", inst, state);
    assert_eq!(pc.eng.config().unwrap().dropbox, w.dropbox);
    assert!(pc.eng.status().enrolled);
}

// ---- item 3: Quit during a save ---------------------------------------------------------------

/// A second engine over the same state whose progress callback cancels at the first report.
fn cancelling_engine(a: &Pc) -> wow_sync_snap::engine::Engine {
    use std::sync::{Arc, OnceLock};
    let cell: Arc<OnceLock<Arc<wow_sync_snap::engine::Hub>>> = Arc::new(OnceLock::new());
    let c2 = cell.clone();
    let hub = wow_sync_snap::engine::Hub::new(
        Arc::new(|_| {}),
        Arc::new(move |_| {
            if let Some(h) = c2.get() {
                h.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        }),
    );
    let _ = cell.set(hub.clone());
    let clock = a.clock.clone();
    wow_sync_snap::engine::Engine::open(
        &a.state_dir,
        hub,
        TestGate::new(),
        Arc::new(move || clock.load(std::sync::atomic::Ordering::SeqCst)),
    )
    .unwrap()
}

fn files_named(dir: &Path, ext: &str) -> Vec<String> {
    tree(dir).into_keys().filter(|k| k.ends_with(ext)).collect()
}

#[test]
fn r13fix4_i3_cancelling_a_save_stops_at_the_next_chunk_and_leaves_nothing() {
    let w = World::new();
    let a = w.pc("Desktop", new_group("Home"));
    a.write_addon(&w, "Alpha", "print('alpha')");
    let big = vec![7u8; 4 * 1024 * 1024];
    for i in 0..3 {
        w.put(&a.addons().join("Alpha").join(format!("data{i}.bin")), &big);
    }
    let mut eng = cancelling_engine(&a);
    let (tx, rx) = std::sync::mpsc::channel();
    // Before the fix the save spun forever on a cancelled read; a hang is the failure.
    let h = std::thread::spawn(move || {
        let r = eng.save_addons(FOLDER);
        let _ = tx.send(());
        (eng, r)
    });
    rx.recv_timeout(std::time::Duration::from_secs(60))
        .expect("the save stopped when cancelled");
    let (_eng, r) = h.join().unwrap();
    assert!(
        matches!(r, Err(wow_sync_snap::SnapError::Cancelled)),
        "{r:?}"
    );
    let group = a.group_dir();
    assert!(
        files_named(&group, ".tmp").is_empty(),
        "no half archive is left"
    );
    assert!(
        a.listing().of(wow_sync_snap::Kind::Addons).is_empty(),
        "nothing was published"
    );
    // The next start has nothing to clean up and saves normally.
    let mut a = a;
    a.eng.save_addons(FOLDER).unwrap();
    assert!(files_named(&group, ".tmp").is_empty());
}

#[test]
fn r13fix4_i3_once_quit_is_confirmed_no_new_work_starts_and_cancel_is_not_reset() {
    use std::sync::{atomic::Ordering, Arc};
    let w = World::new();
    let mut a = w.pc("Desktop", new_group("Home"));
    let b = w.pc("Laptop", join("Home"));
    a.write_addon(&w, "Alpha", "print('alpha')");
    a.eng.save_addons(FOLDER).unwrap();
    let hub = wow_sync_snap::engine::Hub::new(Arc::new(|_| {}), Arc::new(|_| {}));
    let clock = b.clock.clone();
    let mut eng = wow_sync_snap::engine::Engine::open(
        &b.state_dir,
        hub.clone(),
        TestGate::new(),
        Arc::new(move || clock.load(Ordering::SeqCst)),
    )
    .unwrap();
    hub.stopping.store(true, Ordering::SeqCst);
    hub.cancel.store(true, Ordering::SeqCst);
    for _ in 0..3 {
        eng.check_now();
        eng.tick();
    }
    assert!(
        !b.addons().join("Alpha").exists(),
        "the group's add-ons were not applied while stopping"
    );
    assert!(
        hub.cancel.load(Ordering::SeqCst),
        "the stop was not reset by a new check"
    );
    // Keeping the program running lets work continue.
    hub.stopping.store(false, Ordering::SeqCst);
    hub.cancel.store(false, Ordering::SeqCst);
    eng.check_now();
    eng.tick();
    assert!(b.addons().join("Alpha").exists());
}

// ---- item 4: settings whose add-ons are gone are preserved, never relinked ---------------------

#[test]
fn r13fix4_i4_unshared_settings_whose_addons_were_pruned_are_kept_aside_not_relinked() {
    let w = World::new();
    let mut a = w.pc("Desktop", new_group("Home"));
    let mut b = w.pc("Laptop", join("Home"));
    a.write_addon(&w, "Alpha", "print('v1')");
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { v = 1 }");
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    a.eng.set_retention(1, 1).unwrap();
    // B is offline and changes its settings; the group moves on and prunes B's old add-ons.
    b.write_setting(&w, "Alpha.lua", "AlphaDB = { v = 'preserve-unshared-B' }");
    w.advance(3 * 3600 * 1000);
    a.write_addon(&w, "Alpha", "print('v2')");
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { v = 2 }");
    a.eng.save_addons(FOLDER).unwrap();
    let (group_addons, group_settings) = a.current_ids();
    b.sync();
    let l = b.listing();
    let (ca, cs) = l.current();
    assert_eq!(
        ca.map(|x| x.desc.id.clone()),
        group_addons,
        "the group's save stays current"
    );
    assert_eq!(
        cs.map(|x| x.desc.id.clone()),
        group_settings,
        "B's old settings did not win"
    );
    let kept: Vec<_> = l
        .of(wow_sync_snap::Kind::Settings)
        .iter()
        .filter(|x| x.desc.role == wow_sync_snap::Role::Preserved)
        .collect();
    assert_eq!(kept.len(), 1, "B's unshared settings are kept in History");
    assert!(
        kept[0].desc.addons != group_addons,
        "and are not linked to the group's new add-ons"
    );
    let text = std::fs::read_to_string(
        a.settings()
            .join("ACC")
            .join("SavedVariables")
            .join("Alpha.lua"),
    )
    .unwrap();
    assert!(
        !text.contains("preserve-unshared-B"),
        "A is not given B's settings"
    );
}

// ---- item 5: retention is a bound -------------------------------------------------------------

#[test]
fn r13fix4_i5_defaults_hold_three_and_five_and_lowering_retention_prunes_now() {
    let w = World::new();
    let mut a = w.pc("Desktop", new_group("Home"));
    for i in 0..14 {
        a.write_addon(&w, "Alpha", &format!("print({i})"));
        a.write_setting(&w, "Alpha.lua", &format!("AlphaDB = {{ v = {i} }}"));
        w.advance(60 * 1000);
        a.eng.save_addons(FOLDER).unwrap();
        a.sync();
    }
    let l = a.listing();
    let (na, ns) = (
        l.of(wow_sync_snap::Kind::Addons).len(),
        l.of(wow_sync_snap::Kind::Settings).len(),
    );
    assert!(
        na <= 5,
        "{na} add-on snapshots after many saves (3, plus those kept settings go with)"
    );
    assert!(ns <= 5, "{ns} settings snapshots after many saves");
    a.eng.set_retention(1, 1).unwrap();
    let l = a.listing();
    assert_eq!(
        l.of(wow_sync_snap::Kind::Addons).len(),
        1,
        "lowering takes effect at once"
    );
    assert_eq!(l.of(wow_sync_snap::Kind::Settings).len(), 1);
}

// ---- item 8: not enough disk space is refused before anything is written ----------------------

#[test]
fn r13fix4_i8_a_save_and_an_apply_are_refused_when_the_drive_is_nearly_full() {
    let w = World::new();
    let mut a = w.pc("Desktop", new_group("Home"));
    let mut b = w.pc("Laptop", join("Home"));
    a.write_addon(&w, "Alpha", "print('alpha')");
    a.eng.space_probe = |_| Some(1 << 20);
    let e = a.eng.save_addons(FOLDER).unwrap_err().to_string();
    assert!(e.contains("Not enough free disk space"), "{e}");
    assert!(e.contains("nothing was changed"), "{e}");
    assert!(a.listing().of(wow_sync_snap::Kind::Addons).is_empty());
    assert!(files_named(&a.group_dir(), ".tmp").is_empty());
    a.eng.space_probe = |_| Some(100u64 << 30);
    a.eng.save_addons(FOLDER).unwrap();
    // The receiving computer refuses to start an apply it cannot hold.
    b.eng.space_probe = |_| Some(1 << 20);
    b.sync();
    assert!(!b.addons().join("Alpha").exists(), "nothing was applied");
    assert!(
        b.log_text().is_empty() || !b.log_text().contains("Applied"),
        "{}",
        b.log_text()
    );
    b.eng.space_probe = |_| Some(100u64 << 30);
    b.eng.check_now();
    b.sync();
    assert!(b.addons().join("Alpha").exists());
}

// ---- item 9: quiet-check timing is a developer-only line --------------------------------------

#[test]
fn r13fix4_i9_a_quiet_check_is_timed_only_in_dev_mode() {
    use std::sync::{atomic::Ordering, Arc, Mutex};
    for dev in [false, true] {
        let w = World::new();
        let a = w.pc("Desktop", new_group("Home"));
        a.write_addon(&w, "Alpha", "print('alpha')");
        let mut a = a;
        a.eng.save_addons(FOLDER).unwrap();
        let lines = Arc::new(Mutex::new(Vec::<String>::new()));
        let l2 = lines.clone();
        let hub = wow_sync_snap::engine::Hub::new(
            Arc::new(move |s| l2.lock().unwrap().push(s.to_string())),
            Arc::new(|_| {}),
        );
        hub.dev_timing.store(dev, Ordering::SeqCst);
        let clock = a.clock.clone();
        let mut eng = wow_sync_snap::engine::Engine::open(
            &a.state_dir,
            hub,
            TestGate::new(),
            Arc::new(move || clock.load(Ordering::SeqCst)),
        )
        .unwrap();
        for _ in 0..3 {
            eng.check_now();
            eng.tick();
        }
        let text = lines.lock().unwrap().join("\n");
        assert_eq!(text.contains("quiet check"), dev, "dev={dev}: {text}");
    }
}
