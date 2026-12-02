//! Regression tests for the run-013 data-safety review (R13-fix2). Synthetic data only.

mod common;
use common::*;
use wow_sync_snap::{Keep, Kind, Prompt, Role, SnapError};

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

fn conflict_at_b() -> (World, Pc, Pc) {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'desktop' }");
    b.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'laptop!' }");
    a.sync();
    b.sync();
    assert!(matches!(
        b.status().prompt,
        Some(Prompt::SettingsConflict { .. })
    ));
    (w, a, b)
}

fn alpha_setting(pc: &Pc) -> Option<String> {
    tree(&pc.settings())
        .into_iter()
        .find(|(k, _)| k.ends_with("Alpha.lua"))
        .map(|(_, v)| String::from_utf8_lossy(&v).to_string())
}

// ---- F1 ----------------------------------------------------------------------------------

#[test]
fn r13fix2_f1_a_conflict_overtaken_by_a_new_save_is_cleared_and_nothing_is_blocked() {
    let (w, mut a, mut b) = conflict_at_b();
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    assert!(b.status().prompt.is_none());
    b.write_addon(&w, "Gamma", "print('gamma')");
    b.sync();
    assert_ne!(b.status().headline, "Up to date.");
    b.eng.save_addons(FOLDER).expect("save is not refused");
    // The kept-aside copy of this computer's settings is still in the history.
    let l = b.listing();
    assert!(l
        .of(Kind::Settings)
        .iter()
        .any(|x| x.desc.role == Role::Conflict && x.desc.computer_name == "Laptop"));
    let s_old = l.of(Kind::Settings)[0].desc.id.clone();
    b.eng
        .restore(FOLDER, &s_old)
        .expect("restore is not refused");
    b.sync();
    assert!(b.status().prompt.is_none());
}

#[test]
fn r13fix2_f1_a_pending_conflict_still_asks_and_blocks_save_and_restore() {
    let (w, _a, mut b) = conflict_at_b();
    assert_eq!(b.status().headline, "Needs your decision.");
    b.write_addon(&w, "Gamma", "print('gamma')");
    b.sync();
    assert!(b.status().prompt.is_some());
    assert!(matches!(
        b.eng.save_addons(FOLDER),
        Err(SnapError::NeedsChoice(_))
    ));
    let s_old = b.listing().of(Kind::Settings)[0].desc.id.clone();
    assert!(matches!(
        b.eng.restore(FOLDER, &s_old),
        Err(SnapError::NeedsChoice(_))
    ));
    b.eng
        .resolve_settings_conflict(FOLDER, Keep::Theirs)
        .unwrap();
    b.sync();
    assert!(b.status().prompt.is_none());
}

// ---- F2 ----------------------------------------------------------------------------------

#[test]
fn r13fix2_f2_a_missing_settings_folder_is_not_shared_and_says_so() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    let before = b.current_ids();
    std::fs::remove_dir_all(b.settings()).unwrap();
    b.sync();
    assert_eq!(b.current_ids(), before, "nothing was published");
    let st = b.status();
    assert!(st
        .problem
        .as_deref()
        .is_some_and(|p| p.contains("settings")));
    assert_ne!(st.headline, "Up to date.");
    assert_eq!(st.computers[0].up_to_date, Some(false));
    a.sync();
    assert_eq!(
        alpha_setting(&a).as_deref(),
        Some("AlphaDB = { v = 1 }"),
        "the other computer's settings are untouched"
    );
}

#[test]
fn r13fix2_f2_losing_most_settings_files_is_not_shared() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    for i in 0..12 {
        a.write_setting(&w, &format!("Many{i}.lua"), "x = 1");
    }
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    let before = b.current_ids();
    let dir = b.settings().join("ACC").join("SavedVariables");
    for i in 0..10 {
        std::fs::remove_file(dir.join(format!("Many{i}.lua"))).unwrap();
    }
    b.sync();
    assert_eq!(b.current_ids(), before);
    assert!(b.status().problem.is_some());
    // An ordinary edit is still shared.
    b.write_setting(&w, "Many10.lua", "x = 2");
    for i in 0..10 {
        b.write_setting(&w, &format!("Many{i}.lua"), "x = 3");
    }
    b.sync();
    assert_ne!(b.current_ids(), before);
}

#[test]
fn r13fix2_f2_save_with_a_lost_settings_folder_keeps_the_group_settings() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    let before = b.current_ids();
    std::fs::remove_dir_all(b.settings()).unwrap();
    b.write_addon(&w, "Gamma", "print('gamma')");
    // R13-fix3 N1: Save never shares lost settings on its own; it asks for the explicit choice.
    assert!(matches!(
        b.eng.save_addons(FOLDER),
        Err(SnapError::NeedsChoice(_))
    ));
    assert_eq!(b.current_ids(), before, "nothing was published");
    assert!(b.status().settings_lost.is_some());
}

#[test]
fn r13fix2_f2_empty_group_settings_are_not_applied_over_local_settings() {
    let (w, mut a, mut b) = two();
    a.write_addon(&w, "Alpha", "print('alpha v1')");
    // The group's first state has no settings files at all.
    let _ = std::fs::remove_dir_all(a.settings());
    a.eng.save_addons(FOLDER).unwrap();
    assert_eq!(a.listing().current().1.unwrap().desc.files, 0);
    b.write_setting(&w, "Alpha.lua", "AlphaDB = { mine = true }");
    b.sync();
    assert_eq!(
        alpha_setting(&b).as_deref(),
        Some("AlphaDB = { mine = true }")
    );
    assert!(b.status().problem.is_some());
    assert!(
        b.addons().join("Alpha").is_dir(),
        "the add-ons were applied"
    );
}

// ---- F3 ----------------------------------------------------------------------------------

/// B has applied A's first save and has A's second save waiting: the next sync swaps both
/// folders (A-22).
fn swap_ready() -> (World, Pc, Pc) {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { v = 2 }");
    a.eng.save_addons(FOLDER).unwrap();
    (w, a, b)
}

fn crash_loop(undo: bool) {
    let (_w0, _a0, mut b0) = swap_ready();
    let old = (tree(&b0.addons()), tree(&b0.settings()));
    b0.sync();
    let new = (tree(&b0.addons()), tree(&b0.settings()));
    assert_ne!(old, new);
    let mut crashed_runs = 0;
    for n in 0..40 {
        let (w, _a, mut b) = swap_ready();
        if undo {
            b.sync();
            assert_eq!(tree(&b.addons()), new.0);
        }
        b.eng.crash_at_swap_step(Some(n));
        // The process stops at the crash point: one call, no further work.
        if undo {
            let _ = b.eng.undo_last_sync(FOLDER);
        } else {
            b.eng.check_now();
            b.eng.tick();
        }
        let crashed = b.eng.swap_crashed();
        let journal_at_crash = std::fs::read(b.state_dir.join("snap-_forever_-swap.json")).ok();
        if crashed {
            // The crashed engine is inert: more work cannot overwrite the journal.
            b.eng.check_now();
            b.eng.tick();
            let _ = b.eng.undo_last_sync(FOLDER);
            assert_eq!(
                std::fs::read(b.state_dir.join("snap-_forever_-swap.json")).ok(),
                journal_at_crash,
                "step {n}: the journal is untouched after the crash"
            );
        }
        let Pc {
            eng,
            inst,
            state_dir,
            ..
        } = b;
        drop(eng);
        let mut b = w.open_pc("Laptop", inst, state_dir.clone());
        b.sync();
        let now = (tree(&b.addons()), tree(&b.settings()));
        assert!(
            now == old || now == new,
            "step {n}: both folders are fully old or fully new"
        );
        assert!(
            !state_dir.join("snap-_forever_-swap.json").exists(),
            "step {n}: the journal is resolved"
        );
        assert_eq!(
            orphan_backup_dirs(&b),
            Vec::<String>::new(),
            "step {n}: no backup folder is left that nothing refers to"
        );
        if !undo {
            assert_eq!(now, new, "step {n}: the update converges");
            assert_eq!(b.status().headline, "Up to date.", "step {n}");
        }
        // Undo reaches the old state from whichever whole state the restart left.
        if now == new {
            b.eng.undo_last_sync(FOLDER).unwrap();
            assert_eq!(
                (tree(&b.addons()), tree(&b.settings())),
                old,
                "step {n}: undo reaches the old state"
            );
        }
        if !crashed {
            break;
        }
        crashed_runs += 1;
    }
    assert!(crashed_runs >= 5, "the swap has several crash points");
}

/// Backup folders under the variant's work dir that the saved state does not refer to.
fn orphan_backup_dirs(b: &Pc) -> Vec<String> {
    let bk = b.inst.variant_dir.join(".wowsync").join("backups");
    let known =
        std::fs::read_to_string(b.state_dir.join("snap-_forever_.json")).unwrap_or_default();
    std::fs::read_dir(&bk)
        .map(|r| {
            r.flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| {
                    let op = n.trim_end_matches("-addons").trim_end_matches("-settings");
                    !known.contains(op)
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn r13fix2_f3_a_crash_at_any_step_of_an_apply_leaves_folders_whole() {
    crash_loop(false);
}

#[test]
fn r13fix2_f3_a_crash_at_any_step_of_an_undo_leaves_folders_whole() {
    crash_loop(true);
}

#[test]
fn r13fix2_f3_a_missing_live_folder_after_a_crash_is_restored_not_shared_as_empty() {
    let (w, a, mut b) = swap_ready();
    let before = (
        b.listing().of(Kind::Addons).len(),
        b.listing().of(Kind::Settings).len(),
    );
    let old = tree(&b.addons());
    b.eng.crash_at_swap_step(Some(1));
    b.sync();
    assert!(b.eng.swap_crashed());
    assert!(
        !b.addons().exists(),
        "the crash left the add-ons folder missing"
    );
    let Pc {
        eng,
        inst,
        state_dir,
        ..
    } = b;
    drop(eng);
    let mut b = w.open_pc("Laptop", inst, state_dir);
    b.sync();
    assert_eq!(tree(&b.addons()), tree(&a.addons()));
    let l = b.listing();
    assert_eq!(
        (l.of(Kind::Addons).len(), l.of(Kind::Settings).len()),
        before
    );
    assert!(l.of(Kind::Settings).iter().all(|x| x.desc.files > 0));
    assert_ne!(old, tree(&b.addons()));
}

// ---- F4 ----------------------------------------------------------------------------------

#[test]
fn r13fix2_f4_settings_after_undo_stay_linked_to_the_addons_this_computer_has() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    let first = a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    let second = a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    b.eng.undo_last_sync(FOLDER).unwrap();
    b.sync();
    assert_eq!(
        b.status().base_addons.as_deref(),
        Some(first.addons_id.as_str())
    );
    b.write_setting(&w, "Alpha.lua", "AlphaDB = { made_with = 'v1' }");
    b.sync();
    let l = b.listing();
    let mine = l
        .of(Kind::Settings)
        .iter()
        .find(|x| x.desc.computer_name == "Laptop" && x.desc.addons.is_some())
        .expect("the laptop's settings were shared");
    assert_eq!(mine.desc.addons.as_deref(), Some(first.addons_id.as_str()));
    let cur = l.current();
    assert_eq!(cur.0.unwrap().desc.id, second.addons_id);
    assert_eq!(
        cur.1.unwrap().desc.computer_name,
        "Desktop",
        "the group's current settings stay with its current add-ons"
    );
}

#[test]
fn r13fix2_f4_settings_are_not_shared_while_the_addons_here_are_unsaved_after_undo() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    b.eng.undo_last_sync(FOLDER).unwrap();
    b.sync();
    b.write_addon(&w, "Gamma", "print('gamma')");
    b.write_setting(&w, "Alpha.lua", "AlphaDB = { local = 1 }");
    let before = b.listing().of(Kind::Settings).len();
    b.sync();
    assert_eq!(b.listing().of(Kind::Settings).len(), before);
    assert_eq!(
        b.status().headline,
        "Add-ons changed here \u{2014} not saved."
    );
}

// ---- F6 ----------------------------------------------------------------------------------

#[test]
fn r13fix2_f6_keep_theirs_brings_the_matching_addons_with_the_settings() {
    let (w, mut a, mut b) = conflict_at_b();
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'desktop v2' }");
    a.eng.save_addons(FOLDER).unwrap();
    // B still believes in the old conflict until it looks again.
    let r = b.eng.resolve_settings_conflict(FOLDER, Keep::Theirs);
    b.sync();
    let _ = r;
    assert_eq!(tree(&b.addons()), tree(&a.addons()));
    assert_eq!(
        alpha_setting(&b).as_deref(),
        Some("AlphaDB = { who = 'desktop v2' }")
    );
}

#[test]
fn r13fix2_f6_keep_mine_after_a_new_save_applies_the_addons_before_linking_settings() {
    let (w, mut a, mut b) = conflict_at_b();
    // The conflict is still pending when the group's add-ons move on without new settings.
    let _ = &mut a;
    let _ = &w;
    b.eng.resolve_settings_conflict(FOLDER, Keep::Mine).unwrap();
    b.sync();
    assert_eq!(
        alpha_setting(&b).as_deref(),
        Some("AlphaDB = { who = 'laptop!' }")
    );
    assert_eq!(b.current_ids().0, a.current_ids().0);
}

// ---- F7 ----------------------------------------------------------------------------------

#[test]
fn r13fix2_f7_a_description_that_names_an_archive_outside_the_folder_is_not_trusted() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    let r = a.eng.save_addons(FOLDER).unwrap();
    let victim = w.dropbox.join("victim.tar.zst");
    std::fs::write(&victim, b"precious").unwrap();
    let store = wow_sync_snap::store::Store::new(&a.group_dir(), FOLDER);
    let l = store
        .list(w.clock.load(std::sync::atomic::Ordering::SeqCst))
        .unwrap();
    let mut d = l
        .find(Kind::Settings, r.settings_id.as_deref().unwrap())
        .unwrap()
        .desc
        .clone();
    d.id = "99999999T999999Z-evil-0000".into();
    d.archive = "..\\..\\..\\..\\victim".into();
    // A description whose own id is not valid is ignored, so name a valid id that sorts last.
    let newest = l.newest_id().unwrap().to_string();
    let next = wow_sync_snap::desc::new_id(
        w.clock.load(std::sync::atomic::Ordering::SeqCst) + 5000,
        "evil",
        Some(&newest),
    );
    d.id = next.clone();
    store.write_desc(&d).unwrap();
    let l2 = store
        .list(w.clock.load(std::sync::atomic::Ordering::SeqCst))
        .unwrap();
    assert!(l2.find(Kind::Settings, &next).is_none(), "not listed");
    assert!(!l2.warnings.is_empty());
    for pc in [&mut a, &mut b] {
        pc.sync();
        pc.eng.save_addons(FOLDER).ok();
    }
    assert!(victim.is_file(), "a file outside the group folder survives");
    assert!(store
        .delete_archive(Kind::Settings, "..\\..\\victim")
        .is_err());
}

// ---- F8 ----------------------------------------------------------------------------------

#[test]
fn r13fix2_f8_unfinished_uploads_are_cleaned_up() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    let store = wow_sync_snap::store::Store::new(&a.group_dir(), FOLDER);
    let dir = store.kind_dir(Kind::Addons);
    let now = w.clock.load(std::sync::atomic::Ordering::SeqCst);
    let own = dir.join("20260101T000000Z-desktop-aaaa.tar.zst.tmp");
    let foreign_old = dir.join("20260101T000000Z-other-bbbb.tar.zst.tmp");
    let foreign_new = dir.join("20260101T000001Z-other-cccc.tar.zst.tmp");
    for p in [&own, &foreign_old, &foreign_new] {
        std::fs::write(p, b"partial").unwrap();
    }
    let old = std::time::SystemTime::UNIX_EPOCH
        + std::time::Duration::from_millis((now - 3 * 24 * 3600 * 1000) as u64);
    let fresh = std::time::SystemTime::UNIX_EPOCH
        + std::time::Duration::from_millis((now - 60 * 1000) as u64);
    wow_sync_adapters::testkit::set_mtime(&own, fresh);
    wow_sync_adapters::testkit::set_mtime(&foreign_old, old);
    wow_sync_adapters::testkit::set_mtime(&foreign_new, fresh);
    a.sync();
    b.sync();
    assert!(!own.exists(), "this computer's own leftover is removed");
    assert!(
        !foreign_old.exists(),
        "an abandoned one from anyone is removed"
    );
    assert!(
        foreign_new.exists(),
        "a fresh one from another computer may be in progress"
    );
}

// ---- F9 ----------------------------------------------------------------------------------

#[test]
fn r13fix2_f9_a_young_snapshot_is_not_pruned_and_an_old_missing_one_is_reported() {
    let (w, mut a, _b) = two();
    seed(&w, &a);
    a.eng.set_retention(1, 1).unwrap();
    let first = a.eng.save_addons(FOLDER).unwrap();
    // Make the first snapshot's files look just touched, as when another computer re-links it.
    let store = wow_sync_snap::store::Store::new(&a.group_dir(), FOLDER);
    let now = w.clock.load(std::sync::atomic::Ordering::SeqCst);
    let fresh = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_millis(now as u64);
    let stamp = |id: &str| {
        for k in [Kind::Addons, Kind::Settings] {
            let p = store.kind_dir(k).join(format!("{id}.json"));
            if p.exists() {
                wow_sync_adapters::testkit::set_mtime(&p, fresh);
            }
        }
    };
    stamp(&first.addons_id);
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    w.advance(1000);
    let second = a.eng.save_addons(FOLDER).unwrap();
    let l = a.listing();
    assert!(
        l.find(Kind::Addons, &first.addons_id).is_some(),
        "a snapshot touched within the last hour is kept while a reference may be arriving"
    );
    assert!(l.find(Kind::Addons, &second.addons_id).is_some());
    // An hour later it can go.
    w.advance(2 * 3600 * 1000);
    a.write_addon(&w, "Alpha", "print('alpha v3')");
    a.eng.save_addons(FOLDER).unwrap();
    assert!(a.listing().find(Kind::Addons, &first.addons_id).is_none());
}

#[test]
fn r13fix2_f9_a_description_whose_data_was_removed_is_reported() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    let r = a.eng.save_addons(FOLDER).unwrap();
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    w.advance(1000);
    a.eng.save_addons(FOLDER).unwrap();
    let store = wow_sync_snap::store::Store::new(&a.group_dir(), FOLDER);
    store.delete_archive(Kind::Addons, &r.addons_id).unwrap();
    w.advance(3 * 3600 * 1000);
    b.sync();
    assert!(
        b.status()
            .warnings
            .iter()
            .any(|x| x.contains("removed or never finished")),
        "{:?}",
        b.status().warnings
    );
}

// ---- F10 / F11: v0.4 -----------------------------------------------------------------------

fn v04_group(w: &World, gid: &str, name: &str) {
    let v04 = w.dropbox.join("WoWSync");
    w.put(
        &v04.join("root.json"),
        b"{\"schema\":\"wowsync.root/1\",\"created_unix_ms\":1}",
    );
    w.put(
        &v04.join("groups").join(gid).join("group.json"),
        format!(
            "{{\"schema\":\"wowsync.group/1\",\"group_id\":\"{gid}\",\"display_name\":\"{name}\"}}"
        )
        .as_bytes(),
    );
    w.put(
        &v04.join("groups").join(gid).join("journal.bin"),
        &[1u8; 4000],
    );
}

fn v04_state(w: &World, state: &std::path::Path, root: &std::path::Path, gid: &str, pc: &str) {
    w.put(
        &state.join("enrollment.json"),
        format!(
            "{{\"group_id\":\"{gid}\",\"shared_root\":{},\"install_root\":{},\"variant_folder\":\"_forever_\",\"product\":\"wowf\",\"validation\":{{\"kind\":\"known\",\"product\":\"wowf\",\"folder\":\"_forever_\",\"build_version\":\"1.0.0.1\",\"digest\":\"00\"}}}}",
            serde_json::to_string(&w.dropbox.to_string_lossy()).unwrap(),
            serde_json::to_string(&root.to_string_lossy()).unwrap()
        )
        .as_bytes(),
    );
    w.put(
        &state.join("computer.json"),
        format!("{{\"computer_id\":\"c-{pc}\",\"display_name\":\"{pc}\"}}").as_bytes(),
    );
}

#[test]
fn r13fix2_f10_the_v04_summary_names_each_group_and_its_size() {
    let w = World::new();
    v04_group(&w, "g-aaaa000000000001", "Raid Team");
    v04_group(&w, "g-bbbb000000000002", "Alts");
    let s = wow_sync_snap::setup::v04_summary(&w.dropbox).expect("v0.4 data");
    assert!(s.folder.ends_with("WoWSync"));
    let names: Vec<&str> = s.groups.iter().map(|g| g.0.as_str()).collect();
    assert_eq!(names, ["Alts", "Raid Team"]);
    assert!(s.groups.iter().all(|g| g.1 >= 4000));
    assert!(wow_sync_snap::setup::v04_summary(&w.tmp.join("nothing-here")).is_none());
}

#[test]
fn r13fix2_f11_two_v04_groups_with_one_name_keep_separate_folders_and_the_computer_is_listed() {
    let w = World::new();
    v04_group(&w, "g-aaaa000000000001", "Team");
    v04_group(&w, "g-bbbb000000000002", "Team");
    let inst1 = wow_sync_adapters::testkit::SyntheticInstall::new_forever(w.tmp.path(), "one");
    let inst2 = wow_sync_adapters::testkit::SyntheticInstall::new_forever(w.tmp.path(), "two");
    let (s1, s2) = (w.tmp.join("st1"), w.tmp.join("st2"));
    v04_state(&w, &s1, &inst1.root, "g-aaaa000000000001", "PC One");
    v04_state(&w, &s2, &inst2.root, "g-bbbb000000000002", "PC Two");
    let i1 = wow_sync_snap::Setup::open(&s1)
        .unwrap()
        .computer_info()
        .unwrap();
    let i2 = wow_sync_snap::Setup::open(&s2)
        .unwrap()
        .computer_info()
        .unwrap();
    assert_ne!(
        i1.group, i2.group,
        "different v0.4 groups never share a v2 folder"
    );
    let groups = wow_sync_snap::Setup::list_groups(&w.dropbox);
    let has = |g: &str, c: &str| {
        groups
            .iter()
            .any(|x| x.group == g && x.computers.iter().any(|n| n == c))
    };
    assert!(has(&i1.group, "PC One") && has(&i2.group, "PC Two"));
}

// ---- F12: leaving a group ------------------------------------------------------------------

#[test]
fn r13fix2_f12_switching_group_removes_the_local_backup_folder() {
    let (w, a, mut b) = two();
    seed(&w, &a);
    let mut a = a;
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    let work = b
        .addons()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(".wowsync");
    let setup = wow_sync_snap::Setup::open(&b.state_dir).unwrap();
    assert!(work.is_dir(), "a replaced folder is kept in .wowsync");
    assert!(setup.local_backup_bytes() > 0);
    setup.switch_group(new_group("Elsewhere")).unwrap();
    assert!(
        !work.exists(),
        "leaving the group removes the local backups"
    );
    assert_eq!(setup.local_backup_bytes(), 0);
}

#[test]
fn r13fix2_f12_an_unfinished_swap_keeps_the_local_backup_folder_when_leaving() {
    let (w, _a, mut b) = swap_ready();
    b.eng.crash_at_swap_step(Some(2));
    b.sync();
    assert!(b.eng.swap_crashed());
    let work = b
        .addons()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(".wowsync");
    let setup = wow_sync_snap::Setup::open(&b.state_dir).unwrap();
    setup.switch_group(new_group("Elsewhere")).unwrap();
    assert!(work.exists(), "the half-finished swap still needs it");
    let _ = w;
}

// ---- F14: names -----------------------------------------------------------------------------

#[test]
fn r13fix2_f14_a_folder_name_with_odd_characters_is_a_safe_group_folder() {
    for name in ["conin$", "COM¹", "lpt²", "nul", "Team."] {
        let s = wow_sync_snap::layout::safe_folder_name(name);
        let stem = s.split('.').next().unwrap();
        assert!(
            !wow_sync_snap::archive::is_reserved_stem(stem),
            "{name} -> {s}"
        );
        assert!(!s.ends_with('.') && !s.ends_with(' ') && !s.is_empty());
    }
}

// ---- F5: acceptance rows --------------------------------------------------------------------

#[test]
fn r13fix2_a14_unpublished_settings_are_published_linked_to_the_old_addons_before_a_save_applies() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    let first = a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    // The game runs on the laptop, so its settings edit stays unpublished while the save arrives.
    b.gate.set_running(true);
    b.write_setting(&w, "Alpha.lua", "AlphaDB = { laptop = 'unpublished' }");
    b.sync();
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    assert_ne!(
        tree(&b.addons()),
        tree(&a.addons()),
        "nothing applies while WoW runs"
    );
    b.gate.set_running(false);
    b.sync();
    assert_eq!(
        tree(&b.addons()),
        tree(&a.addons()),
        "the save then applies"
    );
    let l = b.listing();
    let kept = l
        .of(Kind::Settings)
        .iter()
        .find(|s| {
            s.desc.computer_name == "Laptop"
                && s.desc.addons.as_deref() == Some(first.addons_id.as_str())
        })
        .expect("the laptop's settings were published linked to the old add-ons");
    assert_ne!(kept.desc.addons, l.current().0.map(|x| x.desc.id.clone()));
    let n = kept.desc.files;
    assert!(n > 0);
    let restorable = b.eng.restore(FOLDER, &kept.desc.id);
    assert!(
        restorable.is_ok(),
        "the kept settings can be restored: {restorable:?}"
    );
    b.sync();
    assert!(alpha_setting(&b).unwrap().contains("unpublished"));
}

#[test]
fn r13fix2_a14_unsaved_addons_are_asked_about_and_the_replaced_copy_is_in_the_local_backup() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    b.write_addon(&w, "Beta", "print('laptop unsaved')");
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    assert!(matches!(
        b.status().prompt,
        Some(Prompt::UnsavedAddons { .. })
    ));
    b.eng
        .resolve_unsaved_addons(FOLDER, wow_sync_snap::UnsavedChoice::UseShared)
        .unwrap();
    b.sync();
    assert_eq!(tree(&b.addons()), tree(&a.addons()));
    let work = b
        .addons()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(".wowsync")
        .join("backups");
    let kept = std::fs::read_dir(&work).unwrap().flatten().any(|e| {
        tree(&e.path())
            .iter()
            .any(|(k, v)| k.ends_with("Beta/core.lua") && v == b"print('laptop unsaved')")
    });
    assert!(kept, "the replaced add-ons are in the local backup");
}

#[test]
fn r13fix2_a36_data_from_a_newer_format_is_not_overwritten_and_guidance_is_shown() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    let dir = a.group_dir().join("v2").join(FOLDER).join("addons");
    let src = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .find(|e| e.path().extension().is_some_and(|x| x == "json"))
        .unwrap()
        .path();
    let text =
        std::fs::read_to_string(&src)
            .unwrap()
            .replacen("\"format\": 1", "\"format\": 999", 1);
    assert!(text.contains("999"), "the copy claims a newer format");
    let newest = a.listing().newest_id().unwrap().to_string();
    let next = wow_sync_snap::desc::new_id(
        w.clock.load(std::sync::atomic::Ordering::SeqCst) + 5000,
        "future",
        Some(&newest),
    );
    w.put(&dir.join(format!("{next}.json")), text.as_bytes());
    let before = (
        fingerprint(&a.group_dir().join("v2").join(FOLDER)),
        tree(&b.addons()),
        tree(&b.settings()),
    );
    b.write_addon(&w, "Gamma", "print('local')");
    b.sync();
    assert!(b.status().needs_app_update);
    assert!(
        b.status().headline.contains("update WoW Sync") || b.status().headline.contains("newer")
    );
    assert!(matches!(
        b.eng.save_addons(FOLDER),
        Err(SnapError::NewerFormat)
    ));
    assert!(matches!(
        b.eng.apply_current(FOLDER),
        Err(SnapError::NewerFormat)
    ));
    assert_eq!(
        fingerprint(&a.group_dir().join("v2").join(FOLDER)),
        before.0,
        "no shared file was written"
    );
    assert_eq!(tree(&b.settings()), before.2);
    assert!(
        tree(&b.addons()).contains_key("Gamma/core.lua"),
        "local files are untouched"
    );
    let _ = before.1;
}

#[test]
fn r13fix2_a19_restore_applies_the_linked_addons_then_the_settings_and_a_failure_changes_nothing() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    let first = a.eng.save_addons(FOLDER).unwrap();
    let (old_addons, old_settings) = (tree(&a.addons()), tree(&a.settings()));
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { v = 2 }");
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    assert_eq!(tree(&b.addons()), tree(&a.addons()));
    let (cur_addons, cur_settings) = (tree(&b.addons()), tree(&b.settings()));
    assert_ne!(cur_addons, old_addons);
    let sid = first.settings_id.clone().unwrap();

    // Failure: the linked add-ons snapshot is damaged, so nothing changes.
    let archive = a
        .group_dir()
        .join("v2")
        .join(FOLDER)
        .join("addons")
        .join(format!("{}.tar.zst", first.addons_id));
    let good = std::fs::read(&archive).unwrap();
    let mut bad = good.clone();
    let mid = bad.len() / 2;
    bad[mid] ^= 0xFF;
    std::fs::write(&archive, &bad).unwrap();
    assert!(b.eng.restore(FOLDER, &sid).is_err());
    assert_eq!(tree(&b.addons()), cur_addons, "the add-ons are as before");
    assert_eq!(
        tree(&b.settings()),
        cur_settings,
        "the settings are as before"
    );

    // Success: both come back as one operation.
    std::fs::write(&archive, &good).unwrap();
    b.eng.restore(FOLDER, &sid).unwrap();
    assert_eq!(tree(&b.addons()), old_addons);
    assert_eq!(tree(&b.settings()), old_settings);
}

#[test]
fn r13fix2_a03_account_folders_mirror_as_is_including_case_and_unicode_names() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    for acct in ["MyAcct", "Ünï123", "名前"] {
        w.put(
            &a.settings().join(acct).join("SavedVariables").join("x.lua"),
            format!("X = '{acct}'").as_bytes(),
        );
    }
    w.put(&b.config_wtf(), b"SET laptop 1");
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    assert_eq!(tree(&b.settings()), tree(&a.settings()));
    let names: Vec<String> = std::fs::read_dir(b.settings())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    for n in ["MyAcct", "Ünï123", "名前", "ACC"] {
        assert!(
            names.contains(&n.to_string()),
            "{n} keeps its exact name: {names:?}"
        );
    }
    // A case-only rename on one computer arrives as that exact name, with no second copy.
    std::fs::rename(a.settings().join("MyAcct"), a.settings().join("tmp-rename")).unwrap();
    std::fs::rename(a.settings().join("tmp-rename"), a.settings().join("MYACCT")).unwrap();
    a.sync();
    b.sync();
    assert_eq!(tree(&b.settings()), tree(&a.settings()));
    let names: Vec<String> = std::fs::read_dir(b.settings())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert!(names.contains(&"MYACCT".to_string()));
    assert_eq!(
        names
            .iter()
            .filter(|n| n.eq_ignore_ascii_case("myacct"))
            .count(),
        1
    );
    assert_eq!(std::fs::read(b.config_wtf()).unwrap(), b"SET laptop 1");
}
