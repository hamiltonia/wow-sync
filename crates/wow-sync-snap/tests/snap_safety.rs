mod common;
use common::*;
use sha2::{Digest, Sha256};
use std::sync::atomic::Ordering;
use wow_sync_adapters::testkit::SyntheticInstall;
use wow_sync_snap::{
    EnrollRequest, GuidedConfirmation, Keep, Kind, Role, Setup, SnapError, WowGate,
};

fn seed(w: &World, a: &Pc) {
    a.write_addon(w, "Alpha", "print('alpha v1')");
    a.write_addon(w, "Beta", "print('beta v1')");
    a.write_setting(w, "Alpha.lua", "AlphaDB = { v = 1 }");
}

fn two() -> (World, Pc, Pc) {
    let w = World::new();
    let a = w.pc("Desktop", new_group("Home"));
    let b = w.pc("Laptop", join("Home"));
    (w, a, b)
}

fn archive_of(pc: &Pc, kind: &str, id: &str) -> std::path::PathBuf {
    pc.group_dir()
        .join("v2")
        .join(FOLDER)
        .join(kind)
        .join(format!("{id}.tar.zst"))
}

fn desc_of(pc: &Pc, kind: &str, id: &str) -> std::path::PathBuf {
    pc.group_dir()
        .join("v2")
        .join(FOLDER)
        .join(kind)
        .join(format!("{id}.json"))
}

#[test]
fn snap_failed_extract_leaves_live_folders_unchanged() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    let before_addons = tree(&b.addons());
    let before_settings = tree(&b.settings());
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    let v2 = a.eng.save_addons(FOLDER).unwrap();
    // The archive has the right size and hash (as its description says) but is not a valid archive.
    let junk =
        b"this is not a zstd stream at all, just bytes that were published with a matching hash"
            .to_vec();
    std::fs::write(archive_of(&a, "addons", &v2.addons_id), &junk).unwrap();
    let dp = desc_of(&a, "addons", &v2.addons_id);
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&dp).unwrap()).unwrap();
    v["size"] = (junk.len() as u64).into();
    v["sha256"] = Sha256::digest(&junk)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect::<String>()
        .into();
    std::fs::write(&dp, serde_json::to_vec(&v).unwrap()).unwrap();
    b.sync();
    assert_eq!(tree(&b.addons()), before_addons);
    assert_eq!(tree(&b.settings()), before_settings);
    assert!(b.status().last_error.is_some());
    assert!(!b
        .addons()
        .parent()
        .unwrap()
        .join(".wowsync")
        .join("staging-x")
        .exists());
    let work = b.inst.variant_dir.join(".wowsync");
    let leftovers: Vec<_> = std::fs::read_dir(&work)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    assert!(
        leftovers.iter().all(|n| !n.starts_with("staging-")),
        "staging is cleaned up: {leftovers:?}"
    );
}

#[test]
fn snap_wow_starting_just_before_the_swap_leaves_live_unchanged() {
    let mut blocked = 0;
    for k in 1..=6 {
        let (w, mut a, mut b) = two();
        seed(&w, &a);
        a.eng.save_addons(FOLDER).unwrap();
        b.sync();
        let before = (tree(&b.addons()), tree(&b.settings()));
        a.write_addon(&w, "Alpha", "print('alpha v2')");
        a.write_setting(&w, "Alpha.lua", "AlphaDB = { v = 2 }");
        a.eng.save_addons(FOLDER).unwrap();
        b.gate.start_after_calls(k);
        match b.eng.apply_current(FOLDER) {
            Err(SnapError::WowRunning) => {
                blocked += 1;
                assert_eq!((tree(&b.addons()), tree(&b.settings())), before, "k={k}");
                let work = b.inst.variant_dir.join(".wowsync");
                let names: Vec<_> = std::fs::read_dir(&work)
                    .map(|rd| {
                        rd.flatten()
                            .map(|e| e.file_name().to_string_lossy().to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                assert!(
                    names.iter().all(|n| !n.starts_with("staging-")),
                    "{names:?}"
                );
            }
            Ok(()) => assert_eq!(tree(&b.addons()), tree(&a.addons()), "k={k}"),
            Err(e) => panic!("unexpected {e}"),
        }
    }
    assert!(blocked >= 1, "WoW starting mid-way was never observed");
}

#[test]
fn snap_prune_keeps_linked_addons_and_conflict_snapshots() {
    let (w, mut a, mut b) = two();
    a.eng.set_retention(1, 1).unwrap();
    seed(&w, &a);
    let first = a.eng.save_addons(FOLDER).unwrap();
    let first_settings = a.current_ids().1.unwrap();
    b.sync();
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'desktop' }");
    b.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'laptop!' }");
    a.sync();
    let theirs = a.current_ids().1.unwrap();
    b.sync();
    let conflict = a
        .listing()
        .of(Kind::Settings)
        .iter()
        .find(|s| s.desc.role == Role::Conflict)
        .expect("conflict copy")
        .desc
        .id
        .clone();
    for i in 0..3 {
        a.write_addon(
            &w,
            "Alpha",
            &format!("print('alpha release number {i} with some length')"),
        );
        a.eng.save_addons(FOLDER).unwrap();
    }
    let l = a.listing();
    let sids = kind_ids(&l, Kind::Settings);
    let aids = kind_ids(&l, Kind::Addons);
    assert!(
        sids.contains(&conflict),
        "an unresolved conflict copy is never pruned"
    );
    assert!(
        sids.contains(&theirs),
        "the snapshot a conflict is about is kept"
    );
    assert!(
        !sids.contains(&first_settings),
        "ordinary old settings are pruned: {sids:?}"
    );
    assert!(
        aids.contains(&first.addons_id),
        "add-ons linked from kept settings are kept: {aids:?}"
    );
    let (ca, cs) = l.current();
    assert!(sids.contains(&cs.unwrap().desc.id) && aids.contains(&ca.unwrap().desc.id));
    // Every kept settings snapshot still has its archive and its linked add-ons.
    for s in l.of(Kind::Settings) {
        assert!(archive_of(&a, "settings", &s.desc.archive).exists());
        if let Some(link) = &s.desc.addons {
            assert!(aids.contains(link), "linked add-ons {link} present");
        }
    }
    let _ = Keep::Mine;
}

#[test]
fn snap_undo_last_sync_restores_the_replaced_state_and_stays_undone() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    let v1_addons = tree(&b.addons());
    let v1_settings = tree(&b.settings());
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { v = 2 }");
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    assert_eq!(tree(&b.addons()), tree(&a.addons()));
    assert!(b.status().can_undo_sync);
    b.eng.undo_last_sync(FOLDER).unwrap();
    assert_eq!(tree(&b.addons()), v1_addons);
    assert_eq!(tree(&b.settings()), v1_settings);
    b.sync();
    assert_eq!(
        tree(&b.addons()),
        v1_addons,
        "the undone state is not applied again by itself"
    );
    b.eng.apply_current(FOLDER).unwrap();
    assert_eq!(tree(&b.addons()), tree(&a.addons()));
}

#[test]
fn snap_undo_restore_returns_the_group_to_what_it_replaced() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    let s1 = a.current_ids().1.unwrap();
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { v = 2 }");
    a.eng.save_addons(FOLDER).unwrap();
    let v2_addons = tree(&a.addons());
    let v2_settings = tree(&a.settings());
    b.sync();
    a.eng.restore(FOLDER, &s1).unwrap();
    a.sync();
    assert!(a.status().can_undo_restore);
    assert_ne!(tree(&a.addons()), v2_addons);
    a.eng.undo_restore(FOLDER).unwrap();
    assert_eq!(tree(&a.addons()), v2_addons);
    assert_eq!(tree(&a.settings()), v2_settings);
    b.sync();
    assert_eq!(tree(&b.addons()), v2_addons);
    assert_eq!(a.current_ids(), b.current_ids());
}

#[test]
fn snap_quiet_check_changes_nothing_and_reports_nothing() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    a.sync();
    b.sync();
    let gen = b.eng.status().generation;
    let progress = b.progress.load(Ordering::SeqCst);
    let logs = b.logs.lock().unwrap().len();
    let drop_before = fingerprint(&w.dropbox);
    let state_before = fingerprint(&b.state_dir);
    for _ in 0..5 {
        w.advance(90_000);
        b.eng.tick();
    }
    assert_eq!(
        b.eng.status().generation,
        gen,
        "no change, no new generation"
    );
    assert_eq!(
        b.progress.load(Ordering::SeqCst),
        progress,
        "no progress events"
    );
    assert_eq!(b.logs.lock().unwrap().len(), logs, "no log lines");
    assert_eq!(
        fingerprint(&w.dropbox),
        drop_before,
        "no writes to the shared folder"
    );
    assert_eq!(
        fingerprint(&b.state_dir),
        state_before,
        "no writes to local state"
    );
}

#[test]
fn snap_settings_exclusions_and_config_wtf_are_never_synced_or_touched() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.write_setting(&w, "Alpha.lua.bak", "desktop backup");
    a.write_setting(&w, "config-cache.wtf", "desktop cache");
    w.put(&a.config_wtf(), b"SET desktop 1");
    w.put(&b.config_wtf(), b"SET laptop 1");
    b.write_setting(&w, "local.old", "laptop old");
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    assert_eq!(std::fs::read(b.config_wtf()).unwrap(), b"SET laptop 1");
    assert_eq!(std::fs::read(a.config_wtf()).unwrap(), b"SET desktop 1");
    assert!(!b
        .settings()
        .join("ACC/SavedVariables/Alpha.lua.bak")
        .exists());
    assert!(!b
        .settings()
        .join("ACC/SavedVariables/config-cache.wtf")
        .exists());
    assert_eq!(
        std::fs::read(b.settings().join("ACC/SavedVariables/local.old")).unwrap(),
        b"laptop old",
        "this computer's own excluded files survive an apply"
    );
    assert!(
        std::fs::read_to_string(b.settings().join("ACC/SavedVariables/Alpha.lua"))
            .unwrap()
            .contains("v = 1")
    );
    assert!(
        !b.status().settings_changed_here,
        "excluded files do not count as changes"
    );
}

#[test]
fn snap_retention_minimum_is_one() {
    let (_w, mut a, _b) = two();
    assert!(matches!(
        a.eng.set_retention(0, 5),
        Err(SnapError::RetentionTooLow)
    ));
    assert!(matches!(
        a.eng.set_retention(3, 0),
        Err(SnapError::RetentionTooLow)
    ));
    a.eng.set_retention(1, 1).unwrap();
    let c = a.eng.config().unwrap();
    assert_eq!((c.retention_addons, c.retention_settings), (1, 1));
}

#[test]
fn snap_save_refused_while_wow_runs_nothing_changed_and_no_snapshot_yet() {
    let (w, mut a, _b) = two();
    seed(&w, &a);
    a.gate.set_running(true);
    assert!(matches!(
        a.eng.save_addons(FOLDER),
        Err(SnapError::WowRunning)
    ));
    assert!(a.listing().addons.is_empty());
    a.gate.set_running(false);
    a.eng.save_addons(FOLDER).unwrap();
    // Saving again with nothing changed is refused rather than creating a duplicate.
    assert!(a.eng.save_addons(FOLDER).is_err());
    assert_eq!(a.listing().addons.len(), 1);
}

#[test]
fn snap_clean_save_after_peer_save_wins_and_older_save_is_reported_superseded() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    a.write_addon(&w, "Alpha", "print('desktop edit')");
    b.write_addon(&w, "Beta", "print('laptop edit')");
    let mine = a.eng.save_addons(FOLDER).unwrap();
    w.advance(30_000);
    let theirs = b.eng.save_addons(FOLDER).unwrap();
    assert!(
        theirs.addons_id > mine.addons_id,
        "the later save is newer even with equal clocks"
    );
    a.sync();
    assert!(
        a.status().superseded.iter().any(|s| s.contains("Laptop")),
        "{:?}",
        a.status().superseded
    );
    assert_eq!(
        a.current_ids().0.as_deref(),
        Some(theirs.addons_id.as_str())
    );
}

#[test]
fn snap_unfamiliar_version_needs_confirmation_and_product_mismatch_is_refused() {
    let w = World::new();
    let _a = w.pc("Desktop", new_group("Home"));
    let inst = wow_sync_adapters::testkit::SyntheticInstall::with_product(
        w.tmp.path(),
        "x-wow",
        "_forever_",
        "wowx",
    );
    let state = w.tmp.join("x-state");
    let setup = wow_sync_snap::Setup::open(&state).unwrap();
    let preview = wow_sync_snap::Setup::preview_variant(&inst.root, "_forever_");
    assert!(!preview.recognized && preview.refused.is_none() && !preview.digest.is_empty());
    let req = |group, confirmation| wow_sync_snap::EnrollRequest {
        dropbox: w.dropbox.clone(),
        install_root: inst.root.clone(),
        folder: "_forever_".into(),
        group,
        computer_name: "Other".into(),
        confirmation,
    };
    assert!(
        setup.enroll(req(new_group("Other Group"), None)).is_err(),
        "no confirmation"
    );
    let half = GuidedConfirmation {
        identity: true,
        scope: false,
        digest: preview.digest.clone(),
    };
    assert!(setup
        .enroll(req(new_group("Other Group"), Some(half)))
        .is_err());
    let stale = GuidedConfirmation {
        identity: true,
        scope: true,
        digest: "not-the-digest".into(),
    };
    assert!(setup
        .enroll(req(new_group("Other Group"), Some(stale)))
        .is_err());
    let good = GuidedConfirmation {
        identity: true,
        scope: true,
        digest: preview.digest.clone(),
    };
    let err = setup
        .enroll(req(join("Home"), Some(good.clone())))
        .unwrap_err();
    assert!(matches!(err, SnapError::Refused(_)), "{err}");
    assert!(
        setup.config().is_none(),
        "a refused enrollment leaves nothing behind"
    );
    let info = setup
        .enroll(req(new_group("Other Group"), Some(good)))
        .unwrap();
    assert!(info.variants[0].guided);
    assert_eq!(info.group, "Other Group");
}

#[test]
fn snap_joining_with_a_name_already_in_the_group_is_refused() {
    let w = World::new();
    let _a = w.pc("Desktop", new_group("Home"));
    let inst = wow_sync_adapters::testkit::SyntheticInstall::new_forever(w.tmp.path(), "dup-wow");
    let setup = wow_sync_snap::Setup::open(&w.tmp.join("dup-state")).unwrap();
    let r = setup.enroll(wow_sync_snap::EnrollRequest {
        dropbox: w.dropbox.clone(),
        install_root: inst.root.clone(),
        folder: "_forever_".into(),
        group: join("Home"),
        computer_name: "desktop".into(),
        confirmation: None,
    });
    assert!(matches!(r, Err(SnapError::Refused(_))));
    let groups = wow_sync_snap::Setup::list_groups(&w.dropbox);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].computers, vec!["Desktop".to_string()]);
}

#[test]
fn snap_removed_computer_keeps_history_cannot_publish_until_reenrolled() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    b.write_addon(&w, "Beta", "print('laptop work')");
    b.eng.save_addons(FOLDER).unwrap();
    let history = a.listing().addons.len();
    let setup = wow_sync_snap::Setup::open(&a.state_dir).unwrap();
    setup.remove_computer("Laptop").unwrap();
    b.sync();
    assert!(b.eng.status().removed_from_group);
    b.write_addon(&w, "Beta", "print('after removal')");
    assert!(matches!(
        b.eng.save_addons(FOLDER),
        Err(SnapError::Refused(_))
    ));
    assert_eq!(a.listing().addons.len(), history, "history stays");
    a.sync();
    assert!(
        a.status().computers.iter().all(|c| c.name != "Laptop"),
        "removed computers are not listed as members"
    );
    let state2 = w.tmp.join("Laptop2-state");
    let s2 = wow_sync_snap::Setup::open(&state2).unwrap();
    let inst2 =
        wow_sync_adapters::testkit::SyntheticInstall::new_forever(w.tmp.path(), "Laptop2-wow");
    s2.enroll(wow_sync_snap::EnrollRequest {
        dropbox: w.dropbox.clone(),
        install_root: inst2.root.clone(),
        folder: "_forever_".into(),
        group: join("Home"),
        computer_name: "Laptop".into(),
        confirmation: None,
    })
    .unwrap();
    let mut c = w.open_pc("Laptop", inst2, state2);
    c.sync();
    assert!(!c.eng.status().removed_from_group);
    assert_eq!(
        tree(&c.addons()),
        tree(&a.addons())
            .into_iter()
            .filter(|(k, _)| tree(&c.addons()).contains_key(k))
            .collect()
    );
}

#[test]
fn snap_unused_computer_is_shown_stale_never_current() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    a.sync();
    let row = |a: &Pc| {
        a.status()
            .computers
            .into_iter()
            .find(|c| c.name == "Laptop")
            .unwrap()
    };
    assert_eq!(row(&a).up_to_date, Some(true));
    w.advance(4 * 60 * 60 * 1000);
    a.sync();
    let r = row(&a);
    assert!(r.stale);
    assert_eq!(
        r.up_to_date, None,
        "a stale report is never described as current"
    );
}

#[test]
fn snap_service_runs_checks_in_the_background_and_stops_quickly_when_idle() {
    use std::time::{Duration, Instant};
    let (w, mut a, _b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    let inst = wow_sync_adapters::testkit::SyntheticInstall::new_forever(w.tmp.path(), "Svc-wow");
    let state = w.tmp.join("Svc-state");
    wow_sync_snap::Setup::open(&state)
        .unwrap()
        .enroll(wow_sync_snap::EnrollRequest {
            dropbox: w.dropbox.clone(),
            install_root: inst.root.clone(),
            folder: "_forever_".into(),
            group: join("Home"),
            computer_name: "Svc".into(),
            confirmation: None,
        })
        .unwrap();
    let gate: std::sync::Arc<dyn WowGate> = TestGate::new();
    let mut o = wow_sync_snap::ServiceOptions::new(
        state,
        std::sync::Arc::new(|_| {}),
        std::sync::Arc::new(|_| {}),
    );
    o.gate = Some(gate);
    o.poll_interval = Duration::from_millis(20);
    o.idle_interval = Duration::from_millis(50);
    let svc = wow_sync_snap::Service::start(o).unwrap();
    let t0 = Instant::now();
    loop {
        let s = svc.status();
        if s.variant(FOLDER).is_some_and(|v| v.base_addons.is_some()) {
            break;
        }
        assert!(
            t0.elapsed() < Duration::from_secs(20),
            "the service never applied the group's state"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(tree(&inst.addons), tree(&a.addons()));
    let t1 = Instant::now();
    let rep = svc.stop(Duration::from_secs(5));
    assert!(rep.finished && rep.waiting_for.is_none());
    assert!(
        t1.elapsed() < Duration::from_secs(2),
        "stop is quick when idle: {:?}",
        t1.elapsed()
    );
}

#[cfg(windows)]
#[test]
fn snap_native_running_fake_client_blocks_apply_until_it_exits() {
    use std::sync::Arc;
    use wow_sync_adapters::testkit::FakeClient;
    use wow_sync_snap::engine::{Engine, Hub};
    use wow_sync_snap::SystemGate;
    let (w, mut a, b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    let clock = w.clock.clone();
    let mut eng = Engine::open(
        &b.state_dir,
        Hub::silent(),
        Arc::new(SystemGate),
        Arc::new(move || clock.load(Ordering::SeqCst)),
    )
    .unwrap();
    assert!(SystemGate.state(&b.inst.variant_dir).closed());
    let client = FakeClient::start(&b.inst.variant_dir);
    assert!(!SystemGate.state(&b.inst.variant_dir).closed());
    eng.tick();
    let st = eng.status();
    assert!(st.variant(FOLDER).unwrap().waiting_for_wow);
    assert!(matches!(
        eng.apply_current(FOLDER),
        Err(SnapError::WowRunning)
    ));
    assert!(matches!(
        eng.save_addons(FOLDER),
        Err(SnapError::WowRunning)
    ));
    assert!(
        tree(&b.addons()).is_empty(),
        "nothing applied while the client runs"
    );
    drop(client);
    eng.check_now();
    eng.tick();
    assert_eq!(tree(&a.addons()), tree(&b.addons()));
}

#[test]
fn snap_progress_counts_files_and_bytes_while_saving_and_applying() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    for i in 0..300 {
        a.write_addon(&w, &format!("Many{i}"), &format!("print({i})"));
    }
    a.sync();
    b.sync();
    a.eng.save_addons(FOLDER).unwrap();
    let saved = a.events.lock().unwrap().clone();
    let publishing: Vec<_> = saved
        .iter()
        .filter(|(e, _)| e.phase == wow_sync_snap::Phase::Publishing && e.kind == Kind::Addons)
        .collect();
    assert!(!publishing.is_empty(), "a save reports progress");
    let last = &publishing.last().unwrap().0;
    assert_eq!(last.files_total, 602 + 2);
    assert_eq!(
        last.files_done, last.files_total,
        "the last report is the full count"
    );
    assert_eq!(last.done, last.total);
    assert!(last.total > 0);
    assert!(
        publishing
            .iter()
            .all(|(_, act)| *act == wow_sync_snap::Activity::Publishing),
        "the status says saving whenever counts are reported"
    );
    // Cheap: 300 add-ons written in a few milliseconds are far from 300 reports.
    assert!(saved.len() < 20, "{} events", saved.len());

    b.sync();
    let applied = b.events.lock().unwrap().clone();
    let extracting: Vec<_> = applied
        .iter()
        .filter(|(e, _)| e.phase == wow_sync_snap::Phase::Extracting && e.kind == Kind::Addons)
        .collect();
    assert!(!extracting.is_empty(), "an apply reports progress");
    let last = &extracting.last().unwrap().0;
    assert_eq!(last.files_done, last.files_total);
    assert_eq!(last.files_total, 602 + 2);
    assert!(extracting
        .iter()
        .all(|(_, act)| *act == wow_sync_snap::Activity::Extracting));
    assert_eq!(b.status().activity, wow_sync_snap::Activity::Idle);
    assert_eq!(a.status().activity, wow_sync_snap::Activity::Idle);
}

#[test]
fn snap_second_first_start_refuses_an_existing_group_name_and_joining_it_makes_one_group() {
    let w = World::new();
    let _a = w.pc("A", new_group("My add-ons"));
    let inst = SyntheticInstall::with_product(w.tmp.path(), "B-wow", FOLDER, "wowf");
    let state = w.tmp.join("B-state");
    let setup = Setup::open(&state).unwrap();
    let request = |group| EnrollRequest {
        dropbox: w.dropbox.clone(),
        install_root: inst.root.clone(),
        folder: FOLDER.to_string(),
        group,
        computer_name: "B".to_string(),
        confirmation: None,
    };
    let err = setup.enroll(request(new_group("My add-ons"))).unwrap_err();
    assert!(matches!(err, wow_sync_snap::SnapError::Refused(_)), "{err}");
    assert!(setup.config().is_none(), "a refused start sets nothing up");
    let groups = Setup::list_groups(&w.dropbox);
    assert_eq!(groups.len(), 1, "no second group was made: {groups:?}");

    let info = setup.enroll(request(join(&groups[0].group))).unwrap();
    assert_eq!(info.group, "My add-ons");
    assert_eq!(Setup::list_groups(&w.dropbox).len(), 1);
    assert_eq!(Setup::list_groups(&w.dropbox)[0].computers.len(), 2);
}

#[test]
fn snap_this_computers_row_carries_its_last_save_or_apply_time() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    let own = |p: &Pc| {
        p.status()
            .computers
            .into_iter()
            .find(|c| c.is_this)
            .unwrap()
    };
    a.eng.save_addons(FOLDER).unwrap();
    a.sync();
    assert!(
        own(&a).last_seen_unix_ms > 0,
        "a save stamps this computer's row"
    );
    w.clock.fetch_add(60_000, Ordering::SeqCst);
    b.sync();
    assert!(
        own(&b).last_seen_unix_ms > 0,
        "an apply stamps this computer's row"
    );
}

#[test]
fn snap_an_unreadable_enrollment_starts_unenrolled_and_offers_setup_again() {
    let w = World::new();
    let a = w.pc("Desktop", new_group("Home"));
    let cfg = a.state_dir.join("snap-config.json");
    assert!(cfg.is_file());
    std::fs::write(&cfg, b"{ not json").unwrap();
    let hub = wow_sync_snap::engine::Hub::silent();
    let clock = w.clock.clone();
    let eng = wow_sync_snap::engine::Engine::open(
        &a.state_dir,
        hub,
        TestGate::new(),
        std::sync::Arc::new(move || clock.load(Ordering::SeqCst)),
    )
    .expect("an unreadable enrollment does not stop the engine");
    assert!(!eng.status().enrolled);
    let setup = Setup::open(&a.state_dir).unwrap();
    assert!(setup.config().is_none());
    let inst = SyntheticInstall::with_product(w.tmp.path(), "again-wow", FOLDER, "wowf");
    setup
        .enroll(EnrollRequest {
            dropbox: w.dropbox.clone(),
            install_root: inst.root.clone(),
            folder: FOLDER.to_string(),
            group: join("Home"),
            computer_name: "Desktop 2".to_string(),
            confirmation: None,
        })
        .expect("setup works again");
}
