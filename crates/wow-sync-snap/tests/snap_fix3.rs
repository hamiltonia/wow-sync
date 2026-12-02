//! Regression tests for the run-013 recheck findings (R13-fix3, N1-N5). Synthetic data only.

mod common;
use common::*;
use wow_sync_snap::{Keep, Kind, Prompt, SnapError};

fn seed(w: &World, a: &Pc) {
    a.write_addon(w, "Alpha", "print('alpha v1')");
    a.write_setting(w, "Alpha.lua", "AlphaDB = { v = 1 }");
    for i in 0..12 {
        a.write_setting(w, &format!("Many{i}.lua"), "x = 1");
    }
}

fn two() -> (World, Pc, Pc) {
    let w = World::new();
    let a = w.pc("Desktop", new_group("Home"));
    let b = w.pc("Laptop", join("Home"));
    (w, a, b)
}

fn settings_files(pc: &Pc) -> usize {
    tree(&pc.settings())
        .keys()
        .filter(|k| !k.ends_with('/'))
        .count()
}

fn find_bytes(root: &std::path::Path, needle: &[u8]) -> Vec<String> {
    tree(root)
        .into_iter()
        .filter(|(_, v)| v.windows(needle.len()).any(|x| x == needle))
        .map(|(k, _)| k)
        .collect()
}

/// A and B share the group; B then deletes ten of its thirteen settings files on purpose.
fn deleted_most_settings() -> (World, Pc, Pc) {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    let dir = b.settings().join("ACC").join("SavedVariables");
    for i in 0..10 {
        std::fs::remove_file(dir.join(format!("Many{i}.lua"))).unwrap();
    }
    b.sync();
    (w, a, b)
}

// ---- N1 ----------------------------------------------------------------------------------

#[test]
fn r13fix3_n1_a_confirmed_share_publishes_a_deliberate_large_deletion() {
    let (_w, mut a, mut b) = deleted_most_settings();
    let before = b.current_ids();
    let st = b.status();
    let lost = st.settings_lost.expect("the choice is offered");
    assert_eq!((lost.was, lost.now, lost.group), (13, 3, 13));
    assert_eq!(lost.removed(), 10);
    assert!(st.problem.is_some());
    assert_ne!(st.headline, "Up to date.");
    // The automatic safeguard stays: nothing is shared by itself.
    b.sync();
    assert_eq!(b.current_ids(), before);
    b.eng.share_settings_as_is(FOLDER).unwrap();
    assert_ne!(b.current_ids().1, before.1, "the deletion was published");
    b.sync();
    assert!(b.status().settings_lost.is_none());
    assert_eq!(b.status().headline, "Up to date.");
    a.sync();
    assert_eq!(settings_files(&a), 3, "the other computer got the deletion");
    // The previous settings stay in History and can be restored.
    let old = b
        .listing()
        .of(Kind::Settings)
        .iter()
        .find(|x| x.desc.files == 13)
        .expect("the old settings are kept")
        .desc
        .id
        .clone();
    b.eng.restore(FOLDER, &old).unwrap();
    assert_eq!(settings_files(&b), 13);
}

#[test]
fn r13fix3_n1_save_addons_never_shares_lost_settings_and_asks() {
    let (w, a, mut b) = deleted_most_settings();
    let before = b.current_ids();
    b.write_addon(&w, "Gamma", "print('gamma')");
    let r = b.eng.save_addons(FOLDER);
    assert!(matches!(r, Err(SnapError::NeedsChoice(_))), "{r:?}");
    assert_eq!(b.current_ids(), before);
    assert!(b.status().settings_lost.is_some());
    assert_ne!(b.status().headline, "Up to date.");
    assert_eq!(settings_files(&a), 13);
}

#[test]
fn r13fix3_n1_applying_the_groups_settings_brings_them_back() {
    let (_w, _a, mut b) = deleted_most_settings();
    b.eng.apply_current(FOLDER).unwrap();
    assert_eq!(settings_files(&b), 13);
    b.sync();
    assert!(b.status().settings_lost.is_none());
    assert_eq!(b.status().headline, "Up to date.");
}

#[test]
fn r13fix3_n1_sharing_is_refused_when_nothing_changed() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    assert!(matches!(
        b.eng.share_settings_as_is(FOLDER),
        Err(SnapError::Refused(_))
    ));
}

// ---- N2 ----------------------------------------------------------------------------------

#[test]
fn r13fix3_n2_a_missing_settings_folder_never_becomes_a_conflict_or_an_empty_group_state() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    std::fs::remove_dir_all(b.settings()).unwrap();
    b.sync();
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'desktop' }");
    a.sync();
    let before = b.listing().of(Kind::Settings).len();
    b.sync();
    let st = b.status();
    assert!(st.prompt.is_none(), "no conflict about a lost folder");
    assert!(st.settings_lost.is_some());
    assert_eq!(
        b.listing().of(Kind::Settings).len(),
        before,
        "no empty Conflict copy was published"
    );
    assert!(b
        .listing()
        .of(Kind::Settings)
        .iter()
        .all(|x| x.desc.files > 0));
}

#[test]
fn r13fix3_n2_keep_mine_refuses_lost_settings() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'desktop' }");
    b.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'laptop' }");
    a.sync();
    b.sync();
    assert!(matches!(
        b.status().prompt,
        Some(Prompt::SettingsConflict { .. })
    ));
    // The folder is then lost while the conflict is pending.
    std::fs::remove_dir_all(b.settings()).unwrap();
    let r = b.eng.resolve_settings_conflict(FOLDER, Keep::Mine);
    assert!(matches!(r, Err(SnapError::NeedsChoice(_))), "{r:?}");
    assert!(b.listing().current().1.unwrap().desc.files > 0);
    // The explicit confirmed action does it.
    b.eng.share_settings_as_is(FOLDER).unwrap();
    assert_eq!(b.listing().current().1.unwrap().desc.files, 0);
    assert!(b.status().prompt.is_none());
}

// ---- N3 ----------------------------------------------------------------------------------

fn swap_ready() -> (World, Pc, Pc) {
    let (w, mut a, mut b) = two();
    a.write_addon(&w, "Alpha", "print('alpha v1')");
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { v = 1 }");
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { v = 2 }");
    a.eng.save_addons(FOLDER).unwrap();
    (w, a, b)
}

fn restart(w: &World, b: Pc) -> Pc {
    let Pc {
        eng,
        inst,
        state_dir,
        ..
    } = b;
    drop(eng);
    w.open_pc("Laptop", inst, state_dir)
}

#[test]
fn r13fix3_n3_settings_written_after_a_crash_are_kept_when_recovery_rolls_back() {
    let mut rolled_back = 0;
    let mut recovered = 0;
    for undo in [false, true] {
        for step in 0..12usize {
            let (w, _a, mut b) = swap_ready();
            if undo {
                b.sync();
            }
            b.eng.crash_at_swap_step(Some(step));
            if undo {
                let _ = b.eng.undo_last_sync(FOLDER);
            } else {
                b.eng.check_now();
                b.eng.tick();
            }
            if !b.eng.swap_crashed() {
                break;
            }
            // WoW runs before the app recovers and writes this session's settings.
            b.write_setting(&w, "Session.lua", "SessionDB = 'PLAYED-AFTER-CRASH'");
            let mut b = restart(&w, b);
            b.sync();
            let hits = find_bytes(w.tmp.path(), b"PLAYED-AFTER-CRASH");
            assert!(
                !hits.is_empty(),
                "undo={undo} step {step}: the session's settings were deleted"
            );
            if !find_bytes(&b.settings(), b"PLAYED-AFTER-CRASH").is_empty() {
                continue;
            }
            rolled_back += 1;
            let kept_by_recovery = find_bytes(w.tmp.path(), b"PLAYED-AFTER-CRASH")
                .iter()
                .any(|p| p.contains("recovered-"));
            if kept_by_recovery {
                recovered += 1;
                assert!(
                    b.status()
                        .warnings
                        .iter()
                        .any(|x| x.contains("interrupted update")),
                    "undo={undo} step {step}: the kept files are mentioned"
                );
            }
        }
    }
    assert!(rolled_back >= 1, "some crash points roll the folder back");
    assert!(recovered >= 1, "some crash points keep a recovered folder");
}

// ---- N5 ----------------------------------------------------------------------------------

#[test]
fn r13fix3_n5_a_conflict_with_no_current_settings_is_cleared_not_stuck() {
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
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    let r = a.eng.save_addons(FOLDER).unwrap();
    let l = a.listing();
    let s = l
        .find(Kind::Settings, r.settings_id.as_deref().unwrap())
        .unwrap();
    let p = wow_sync_snap::store::Store::new(&a.group_dir(), FOLDER)
        .archive_path(Kind::Settings, &s.desc.archive);
    std::fs::remove_file(&p).unwrap();
    w.advance(2 * 60 * 60 * 1000);
    b.sync();
    assert!(b.status().prompt.is_none());
    b.write_addon(&w, "Gamma", "print('gamma')");
    let save = b.eng.save_addons(FOLDER);
    assert!(
        !matches!(save, Err(SnapError::NeedsChoice(_))),
        "not blocked by a conflict nobody can answer: {save:?}"
    );
}

#[test]
fn r13fix3_n5_a_refused_save_never_reads_up_to_date() {
    // A pending conflict.
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'desktop' }");
    b.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'laptop!' }");
    a.sync();
    b.sync();
    b.write_addon(&w, "Gamma", "print('gamma')");
    b.sync();
    let r = b.eng.save_addons(FOLDER);
    assert!(matches!(r, Err(SnapError::NeedsChoice(_))));
    assert_ne!(b.status().headline, "Up to date.");

    // Lost settings.
    let (w, _a, mut b) = deleted_most_settings();
    b.write_addon(&w, "Gamma", "print('gamma')");
    assert!(b.eng.save_addons(FOLDER).is_err());
    b.sync();
    assert_ne!(b.status().headline, "Up to date.");
}
