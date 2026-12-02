mod common;
use common::*;
use std::sync::atomic::Ordering;
use wow_sync_snap::{Keep, SnapError, UnsavedChoice};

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

#[test]
fn snap_scenario1_save_addons_then_peer_applies_both_kinds() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.sync();
    assert!(a.status().no_snapshot_yet);
    let rep = a.eng.save_addons(FOLDER).unwrap();
    assert!(rep.settings_id.is_some());
    b.sync();
    assert_eq!(tree(&a.addons()), tree(&b.addons()));
    assert_eq!(tree(&a.settings()), tree(&b.settings()));
    a.sync();
    let (ca, cs) = a.current_ids();
    assert_eq!(ca.as_deref(), Some(rep.addons_id.as_str()));
    for pc in [&a, &b] {
        let s = pc.status();
        assert_eq!(s.current_addons.as_ref().map(|x| &x.id), ca.as_ref());
        assert_eq!(s.current_settings.as_ref().map(|x| &x.id), cs.as_ref());
        assert_eq!(s.base_addons, ca, "{}", pc.name);
        assert!(
            !s.addons_changed_here && !s.settings_changed_here,
            "{}",
            pc.name
        );
        assert_eq!(s.headline, "Up to date.", "{}", pc.name);
    }
    let l = a.listing();
    let (_, s) = l.current();
    assert_eq!(s.unwrap().desc.addons.as_deref(), ca.as_deref());
    w.advance(1000);
}

#[test]
fn snap_scenario2_settings_publish_when_wow_closes_and_peer_applies() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    a.sync();
    b.sync();
    let addons_before = tree(&a.addons());
    b.gate.set_running(true);
    b.write_setting(&w, "Alpha.lua", "AlphaDB = { v = 2, extra = true }");
    b.sync();
    assert!(b.status().settings_changed_here);
    assert_eq!(
        a.current_ids().1,
        b.status().base_settings,
        "nothing published while WoW runs"
    );
    b.gate.set_running(false);
    b.sync();
    assert_ne!(a.current_ids().1, a.status().base_settings);
    a.sync();
    assert_eq!(tree(&a.settings()), tree(&b.settings()));
    assert_eq!(
        tree(&a.addons()),
        addons_before,
        "add-ons untouched by a settings update"
    );
    assert_eq!(a.status().base_settings, b.status().base_settings);
    let (_, s) = (a.listing(), a.current_ids().1);
    assert!(s.is_some());
}

#[test]
fn snap_scenario3_offline_settings_conflict_keeps_both_and_asks() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'desktop' }");
    b.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'laptop!' }");
    a.sync();
    let desktop_id = a.current_ids().1.unwrap();
    b.sync();
    let st = b.status();
    match st.prompt {
        Some(wow_sync_snap::Prompt::SettingsConflict { theirs, mine }) => {
            assert_eq!(theirs.id, desktop_id);
            assert_eq!(mine.role, wow_sync_snap::Role::Conflict);
        }
        other => panic!("expected a conflict prompt, got {other:?}"),
    }
    assert_eq!(
        a.current_ids().1.as_deref(),
        Some(desktop_id.as_str()),
        "the conflict copy is never current"
    );
    let l = b.listing();
    assert!(l
        .of(wow_sync_snap::Kind::Settings)
        .iter()
        .any(|s| s.desc.role == wow_sync_snap::Role::Conflict));
    assert!(
        std::fs::read_to_string(b.settings().join("ACC/SavedVariables/Alpha.lua"))
            .unwrap()
            .contains("laptop")
    );
    b.eng
        .resolve_settings_conflict(FOLDER, Keep::Theirs)
        .unwrap();
    assert!(b.status().prompt.is_none());
    b.sync();
    assert_eq!(tree(&a.settings()), tree(&b.settings()));
    assert!(
        b.status().can_undo_sync,
        "the laptop's own copy is in a local backup"
    );
}

#[test]
fn snap_scenario3_keep_mine_publishes_this_computers_settings() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'desktop' }");
    b.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'laptop!' }");
    a.sync();
    b.sync();
    b.eng.resolve_settings_conflict(FOLDER, Keep::Mine).unwrap();
    b.sync();
    a.sync();
    assert_eq!(tree(&a.settings()), tree(&b.settings()));
    assert!(
        std::fs::read_to_string(a.settings().join("ACC/SavedVariables/Alpha.lua"))
            .unwrap()
            .contains("laptop")
    );
    assert!(a.status().prompt.is_none() && b.status().prompt.is_none());
}

#[test]
fn snap_scenario4_restore_reaches_offline_peer() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    let v1 = a.eng.save_addons(FOLDER).unwrap();
    let v1_settings = a.current_ids().1.unwrap();
    b.sync();
    let v1_tree = tree(&a.addons());
    a.write_addon(&w, "Alpha", "print('alpha BROKEN version')");
    a.write_addon(&w, "Gamma", "print('new')");
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { v = 'broken' }");
    let v2 = a.eng.save_addons(FOLDER).unwrap();
    assert_ne!(v1.addons_id, v2.addons_id);
    // B was offline for the broken save and never applied it.
    a.eng.restore(FOLDER, &v1_settings).unwrap();
    assert_eq!(tree(&a.addons()), v1_tree);
    b.sync();
    assert_eq!(tree(&b.addons()), v1_tree);
    assert_eq!(tree(&a.settings()), tree(&b.settings()));
    assert!(
        std::fs::read_to_string(b.settings().join("ACC/SavedVariables/Alpha.lua"))
            .unwrap()
            .contains("v = 1")
    );
    assert_eq!(a.current_ids(), b.current_ids());
    let rejected = std::fs::read_to_string(b.addons().join("Alpha/core.lua")).unwrap();
    assert!(!rejected.contains("BROKEN"));
}

#[test]
fn snap_scenario4_offline_peer_with_the_bad_release_is_pulled_back() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    let good = a.current_ids().1.unwrap();
    b.sync();
    a.write_addon(&w, "Alpha", "print('alpha BROKEN version')");
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    assert!(std::fs::read_to_string(b.addons().join("Alpha/core.lua"))
        .unwrap()
        .contains("BROKEN"));
    a.eng.restore(FOLDER, &good).unwrap();
    b.sync();
    assert!(std::fs::read_to_string(b.addons().join("Alpha/core.lua"))
        .unwrap()
        .contains("alpha v1"));
    assert_eq!(tree(&a.addons()), tree(&b.addons()));
}

#[test]
fn snap_scenario5_unsaved_addons_prompt_before_replacing() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    b.write_addon(&w, "Beta", "print('laptop local edit, not saved')");
    b.sync();
    assert!(b.status().addons_changed_here);
    a.write_addon(&w, "Alpha", "print('alpha v2 from desktop')");
    a.eng.save_addons(FOLDER).unwrap();
    let before = tree(&b.addons());
    b.sync();
    assert!(matches!(
        b.status().prompt,
        Some(wow_sync_snap::Prompt::UnsavedAddons { .. })
    ));
    assert_eq!(
        tree(&b.addons()),
        before,
        "nothing replaced before the answer"
    );
    b.eng
        .resolve_unsaved_addons(FOLDER, UnsavedChoice::UseShared)
        .unwrap();
    b.sync();
    assert_eq!(tree(&b.addons()), tree(&a.addons()));
    assert!(b.status().prompt.is_none());
    assert!(b.status().can_undo_sync);
}

#[test]
fn snap_scenario5_save_mine_makes_the_laptop_the_group() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    b.write_addon(&w, "Beta", "print('laptop local edit, not saved')");
    a.write_addon(&w, "Alpha", "print('alpha v2 from desktop')");
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    b.eng
        .resolve_unsaved_addons(FOLDER, UnsavedChoice::SaveMine)
        .unwrap();
    a.sync();
    assert_eq!(tree(&a.addons()), tree(&b.addons()));
    assert!(std::fs::read_to_string(a.addons().join("Beta/core.lua"))
        .unwrap()
        .contains("laptop local edit"));
}

#[test]
fn snap_scenario6_nothing_applied_while_wow_runs() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.gate.set_running(true);
    b.sync();
    assert!(b.status().waiting_for_wow);
    assert!(tree(&b.addons()).is_empty());
    assert!(matches!(
        b.eng.apply_current(FOLDER),
        Err(SnapError::WowRunning)
    ));
    assert!(matches!(
        b.eng.save_addons(FOLDER),
        Err(SnapError::WowRunning)
    ));
    assert!(tree(&b.addons()).is_empty());
    b.gate.set_running(false);
    b.sync();
    assert_eq!(tree(&a.addons()), tree(&b.addons()));
    assert!(!b.status().waiting_for_wow);
}

#[test]
fn snap_scenario7_partial_archive_is_not_applied_until_complete_and_matching() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    let rep = a.eng.save_addons(FOLDER).unwrap();
    let archive = a
        .group_dir()
        .join("v2")
        .join(FOLDER)
        .join("addons")
        .join(format!("{}.tar.zst", rep.addons_id));
    let full = std::fs::read(&archive).unwrap();
    // Half delivered.
    std::fs::write(&archive, &full[..full.len() / 2]).unwrap();
    b.sync();
    assert!(
        tree(&b.addons()).is_empty(),
        "a partial archive is never applied"
    );
    assert!(b.status().waiting_for_dropbox);
    // Complete size but wrong bytes: the hash check stops it before anything changes.
    let mut bad = full.clone();
    let mid = bad.len() / 2;
    bad[mid] ^= 0xFF;
    std::fs::write(&archive, &bad).unwrap();
    b.sync();
    assert!(
        tree(&b.addons()).is_empty(),
        "a wrong hash is never applied"
    );
    assert!(b.status().last_error.is_some());
    // Delivered completely.
    std::fs::write(&archive, &full).unwrap();
    b.sync();
    assert_eq!(tree(&a.addons()), tree(&b.addons()));
    assert!(b.status().last_error.is_none());
}

#[test]
fn snap_scenario7_archive_without_description_is_ignored() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    let rep = a.eng.save_addons(FOLDER).unwrap();
    let kind_dir = a.group_dir().join("v2").join(FOLDER).join("addons");
    for e in std::fs::read_dir(&kind_dir).unwrap().flatten() {
        if e.path().extension().is_some_and(|x| x == "json") {
            std::fs::rename(e.path(), e.path().with_extension("held")).unwrap();
        }
    }
    b.sync();
    assert!(tree(&b.addons()).is_empty());
    assert!(b.status().no_snapshot_yet);
    for e in std::fs::read_dir(&kind_dir).unwrap().flatten() {
        if e.path().extension().is_some_and(|x| x == "held") {
            std::fs::rename(e.path(), e.path().with_extension("json")).unwrap();
        }
    }
    b.sync();
    assert_eq!(tree(&a.addons()), tree(&b.addons()));
    assert_eq!(
        b.status().base_addons.as_deref(),
        Some(rep.addons_id.as_str())
    );
}

#[test]
fn snap_scenario8_v04_upgrade_keeps_group_and_leaves_v04_data_alone() {
    let w = World::new();
    let inst = wow_sync_adapters::testkit::SyntheticInstall::new_forever(w.tmp.path(), "old-wow");
    let state = w.tmp.join("old-state");
    std::fs::create_dir_all(&state).unwrap();
    let gid = "g-0123456789abcdef";
    let v04 = w.dropbox.join("WoWSync");
    w.put(
        &v04.join("root.json"),
        b"{\"schema\":\"wowsync.root/1\",\"created_unix_ms\":1}",
    );
    w.put(
        &v04.join("groups").join(gid).join("group.json"),
        format!("{{\"schema\":\"wowsync.group/1\",\"group_id\":\"{gid}\",\"product\":\"wowf\",\"variant_label\":\"x\",\"display_name\":\"Old Group\",\"created_by\":\"c\",\"created_unix_ms\":1}}").as_bytes(),
    );
    w.put(
        &v04.join("groups").join(gid).join("journal.bin"),
        b"legacy journal bytes",
    );
    w.put(
        &state.join("enrollment.json"),
        format!(
            "{{\"schema\":\"wowsync.local-enrollment/1\",\"group_id\":\"{gid}\",\"enrollment_id\":\"e1\",\"shared_root\":{},\"install_root\":{},\"variant_folder\":\"_forever_\",\"product\":\"wowf\",\"validation\":{{\"kind\":\"known\",\"product\":\"wowf\",\"folder\":\"_forever_\",\"build_version\":\"1.0.0.1\",\"mapping_id\":\"m\",\"digest\":\"00\",\"eligible\":1,\"blocked\":0,\"identity_confirmed\":false,\"scope_confirmed\":false}},\"next_seq\":3}}",
            serde_json::to_string(&w.dropbox.to_string_lossy()).unwrap(),
            serde_json::to_string(&inst.root.to_string_lossy()).unwrap()
        )
        .as_bytes(),
    );
    w.put(&state.join("computer.json"), b"{\"schema\":\"wowsync.local-computer/1\",\"computer_id\":\"c1\",\"display_name\":\"Old PC\",\"created_unix_ms\":1}");
    let legacy_state = tree(&state);
    let v04_before = fingerprint(&v04);
    let v04_bytes = tree(&v04);

    let setup = wow_sync_snap::Setup::open(&state).unwrap();
    let info = setup.computer_info().expect("migrated");
    assert_eq!(info.group, "Old Group");
    assert_eq!(info.name, "Old PC");
    assert!(info.v04_data_present);
    let mut pc = w.open_pc("Old PC", inst, state.clone());
    pc.sync();
    let s = pc.status();
    assert!(s.no_snapshot_yet);
    assert!(s.headline.starts_with("No snapshot yet"));
    pc.write_addon(&w, "Alpha", "print('x')");
    pc.eng.save_addons(FOLDER).unwrap();
    assert_eq!(fingerprint(&v04), v04_before, "v0.4 data is never written");
    assert_eq!(tree(&v04), v04_bytes);
    let after = tree(&state);
    for (k, v) in &legacy_state {
        assert_eq!(after.get(k), Some(v), "legacy state file {k} is untouched");
    }
    assert!(after.contains_key("snap-config.json"));
    assert!(pc.group_dir().ends_with("Old Group"));
    // Only an explicit request removes it.
    setup.remove_v04_data().unwrap();
    assert!(!v04.exists());
    let _ = Ordering::SeqCst;
}
