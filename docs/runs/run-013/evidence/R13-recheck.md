# R13-recheck — verification of R13-fix2

Reviewer: R13-recheck (read-only on product code). Worktree
`D:\GitHub\wow-sync.worktrees\R13-recheck`, branch `run013/R13-recheck` from
main `5af8840`. Diff reviewed: `git diff f7463c0..a219c93 -- crates`.
Labs: `D:\WoWSyncLab\R13-recheck\` only (cargo target dir). No real WoW install,
Dropbox, demo folder or app state touched.

## Method

- Code read of every changed function in the fix2 diff (eval.rs `settings_lost`,
  `decide`, `publish_settings`; ops.rs `reconcile_conflict`, `save_inner`,
  `apply_current_state`, `record_settings_conflict`, `resolve_settings_conflict`,
  `undo_sync_inner`, `prune`; engine.rs `recover_swaps`, `rollback_swap`,
  `publish_ref`, `apply`, `swap_and_record`, `trim_backups`, `clean_staging`;
  store.rs listing/`archive_path`/`touch_desc`/`clean_tmps`; archive.rs
  `extract_verified`).
- Scratch integration tests `crates\wow-sync-snap\tests\zz_recheck.rs`
  (not committed; source in the appendix), run with
  `cargo test -p wow-sync-snap --test zz_recheck -- --nocapture --test-threads=1`
  (`CARGO_TARGET_DIR=D:\WoWSyncLab\R13-recheck\target`), Windows 11 host,
  synthetic install + shared synthetic Dropbox from `tests/common`.
  Result: 7 passed, 0 failed. Tests named `recheck_n*` *pass by asserting the
  defective behaviour*, i.e. they confirm the finding.
- Limitation: the harness Dropbox has no propagation lag, so F9 / A-14 ordering
  races were reasoned, not executed.

## Verdicts

| Finding | Verdict | Notes |
|---|---|---|
| F1 conflict clearing | **fixed** | residual N5 |
| F2 lost settings | **fixed for automatic paths** | residuals N1, N2 |
| F3 swap journal | **fixed** (for real crash semantics) | residual N3; fix2 crash tests invalid (N4) |
| F4 settings link | **fixed** | |
| F6 resolve order | **fixed** | |
| F7 archive name validation | **fixed** | |
| F9 prune race | **partly fixed** | main window unchanged; see below |
| F13 verified extract | **fixed** | |
| A-14 `decide` | **fixed** | |

### F1 — fixed
`reconcile_conflict` (ops.rs:27) clears a pending conflict when the group's
current settings are no longer "theirs" or "mine" is no longer listed, and marks
mine resolved. Can this computer's copy be lost? No: the conflict "mine" copy is
already a published snapshot, the local live folder is untouched by clearing, the
next `decide` re-detects unshared local settings (new conflict or Preserved
copy), and the swap backup holds the pre-apply folder. Residuals:
- While `l.arriving` the conflict stays (transient, acceptable).
- When the current add-ons have no complete linked settings (`cur_s` None,
  ops.rs:36) the conflict is neither cleared nor shown → N5.
- The message says the resolved copy "stays in the history"; it is subject to
  normal retention afterwards (with retention 1 prunable after the 1 h in-flight
  delay). Wording overstates; minor, not separately numbered.

### F2 — fixed for automatic paths
`settings_lost` (eval.rs:141, rule eval.rs:157: missing, 0 files, or <½ of a
base with ≥10 files) blocks automatic publish in `publish_settings` and Save
(ops.rs:95/101 reuses the last good settings), and `apply_current_state`
refuses to replace a non-empty live folder with a 0-file snapshot
(ops.rs:260). No automatic path publishing an empty snapshot was found.
Residuals:
- The apply guard only catches exactly 0 files, not the "under half" heuristic
  (a 1-file snapshot over a 13-file folder is applied). Minor, covered by the
  publish-side guard on the authoring computer.
- `settings_lost` returns None when `settings_base` or its manifest is missing
  (fresh join / pruned base) → no protection in that state. Minor.
- N1 (deliberate deletion cannot be shared) and N2 (conflict/Keep mine path has
  no lost check).

### F3 — fixed (for real crashes)
With a correct single-tick crash followed by a restart
(`recheck_f3_apply_crash_single_tick_then_restart`, steps 0–7;
`recheck_f3_undo_crash_single_call_then_restart`, steps 0–6) every step
converges to a whole old or new state, Undo reaches the previous state and no
backup folder is orphaned. In production every mutating path calls
`recover_swaps` before writing a new journal, so the journal is never
overwritten. Recovery never deletes the only copy of data that existed at crash
time. Residuals: N3 (data created *after* the crash), N4 (the fix2 tests do not
test this), and minor: `trim_backups` is not run after a "done" recovery, and a
crash between `trim_backups` and `set_vstate` can leave vstate naming a deleted
oldest backup (Undo of the oldest step fails cleanly).

### F4 — fixed
`publish_settings` links settings to the held add-ons snapshot whose archive
equals `addons_base`; it does not publish while add-ons are locally changed and
raises a problem if no such snapshot is held. Note (by design): after Undo, a
new group settings snapshot makes `apply_current_state` re-apply the declined
add-ons ("until it changes").

### F6 — fixed
Keep theirs applies add-ons first and clears declines; Keep mine applies the
linked add-ons first and refuses when local add-ons have unsaved changes.

### F7 — fixed
Listing rejects descs whose `archive` is not a valid id; `archive_path` maps
invalid names to an inert `invalid-archive-name…` path; `delete_archive`
refuses.

### F9 — partly fixed
Added: missing-archive warning (store.rs:249) and prune skips descs touched
within `INFLIGHT_MS` (ops.rs:744). But `publish_ref` (engine.rs:561, touch at
engine.rs:578) only touches the *source* desc, written at the same moment as the
new reference, so a peer that prunes before receiving either file has the same
window as before. A-14/Preserved `publish_new` linked to old add-ons does not
touch the linked add-ons desc. Side effects (minor): `touch_desc`
(store.rs:308) rewrites another computer's desc — risks Dropbox conflicted
copies, can resurrect a desc a peer just pruned (archive gone → permanent
warning, never pruned), and a stale touch can overwrite `resolved=true`.
Suggested: keep the referenced snapshot alive by checking the reference/link
age in prune (any held snapshot named by a ref or link newer than
`INFLIGHT_MS`), rather than mutating descs.

### F13 — fixed
`extract_verified` hashes exactly the bytes read, drains the rest, compares
before the swap and discards staging on mismatch.

### A-14 — fixed
If `base_is_current`, unshared settings publish as Normal linked to the held
old add-ons; otherwise the Preserved path links to `addons_base`, the current
settings stay the incoming computer's
(`recheck_a14_incoming_save_with_new_settings_preserves_unshared` passes).
Reasoned orderings with two concurrent computers: a peer may briefly apply
S_B linked to A1 before A2 arrives; a resulting conflict is reconciled via
Preserved; no loss path found. Note: if the old add-ons were pruned
(retention 1) `publish_settings` raises a problem and Preserved links to a
missing add-ons id; data is kept.

## New findings

### N1 — major — deliberate large settings deletion can never be shared
- Where: eval.rs:157 (`settings_lost` rule), ops.rs:79 / ops.rs:95–101 (Save).
- Scenario (`recheck_n1…`): B deletes 10 of 13 settings files on purpose.
  B shows a persistent problem. Save with unchanged add-ons is refused
  ("Nothing to save", ops.rs:79). After changing an add-on, Save reuses the old
  13-file settings, so the deletion is never shared and the problem stays. The
  only offered action ("Apply the group's state") restores the deleted files.
  No GUI path expresses the user's intent (R-12 stuck state; user intent
  silently overridden).
- Fix: when the lost heuristic fires, offer an explicit confirmed action
  "Share my settings as they are" (publish current live settings, also when
  add-ons are unchanged), and make the problem text name both choices.

### N2 — minor — conflict / Keep mine path publishes empty settings
- Where: ops.rs:320 `record_settings_conflict` (called eval.rs:385) and the
  `Keep::Mine` branch ops.rs:396 have no `settings_lost` check.
- Scenario (`recheck_n2…`): B's `WTF\Account` is missing; A changes settings;
  B records a conflict whose Mine copy has 0 files; prompt shows only "Needs
  your decision". Keep mine publishes a 0-file *current* group settings
  snapshot. A's F2 apply guard then leaves A's folder alone and shows a problem,
  so loss is contained, but the group's current settings are empty.
- Fix: run `settings_lost` before recording a conflict (treat as "lost": apply
  theirs or show the lost problem), and in Keep mine refuse/confirm when mine is
  lost.

### N3 — minor — swap rollback deletes a live folder created after the crash
- Where: engine.rs:248 `rollback_swap`, discard at engine.rs:257/278.
- Scenario (`recheck_n3…`, single tick): crash at apply step 3 or 4 (settings
  live renamed away). WoW is started before the app restarts and writes
  `WTF\Account\Session.lua`. On recovery `rollback_swap` moves that live folder
  to `discard-<op>` and deletes it — no copy remains.
- Fix: move an unexpected live folder into a recovery/backup location (or
  record it as a visible recovery exception) instead of deleting it.

### N4 — minor (evidence) — fix2 crash tests do not test real crashes
- Where: tests/snap_review.rs:201 `crash_loop` (b.sync() at :211/:218),
  engine.rs:198 `crash_point`, engine.rs:829 journal save.
- Scenario: after the injected crash the test keeps ticking the same engine;
  the next apply writes a new journal (overwriting the crash journal) before
  failing at `crash_point`, so recovery acts on the wrong journal. A debug run
  at step 6 showed the previous add-ons orphaned in backups and Undo returning
  the new version, yet the fix2 tests pass. Fix2's F3 claim therefore rests on
  invalid evidence (my single-tick tests show F3 itself holds).
- Fix: make the engine inert after an injected crash (refuse journal writes /
  all mutations) and use one tick then restart in the crash tests; assert no
  orphaned backups and Undo reaches the old state.

### N5 — minor — conflict with no current settings is hidden but blocks Save
- Where: ops.rs:36 (`let Some(cur_s) = cur_s else` returns without clearing),
  ops.rs:56 (Save refusal).
- Scenario (`recheck_n5…`): B has a pending conflict; the group's current
  settings archive is removed/never arrives. Output: prompt `false`, headline
  "Up to date.", current settings `None`, warning "…was removed or never
  finished arriving…", and Save returns `NeedsChoice("Choose what to do about
  the settings conflict first.")`. The user is told to choose but no choice is
  shown. Self-heals only when a new group settings snapshot arrives.
- Fix: when `cur_s` is None, clear the conflict (mine is still listed and
  local data intact) or keep showing the prompt.

## Counts
Blocker 0, major 1 (N1), minor 4 (N2–N5).

## Appendix — scratch test source (not committed)

```rust//! R13-recheck scratch tests (not committed). Each asserts the behaviour observed.

mod common;
use common::*;
use wow_sync_snap::{Keep, Kind, Prompt, Role};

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

fn settings_files(pc: &Pc) -> usize {
    tree(&pc.settings()).keys().filter(|k| !k.ends_with('/')).count()
}

fn find_bytes(root: &std::path::Path, needle: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    for (k, v) in tree(root) {
        if v.windows(needle.len()).any(|x| x == needle) {
            out.push(k);
        }
    }
    out
}

/// N1: a deliberate removal of most settings files can never be shared by any GUI action.
#[test]
fn recheck_n1_deliberate_large_settings_deletion_cannot_be_shared() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    for i in 0..12 {
        a.write_setting(&w, &format!("Many{i}.lua"), "x = 1");
    }
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    let dir = b.settings().join("ACC").join("SavedVariables");
    for i in 0..10 {
        std::fs::remove_file(dir.join(format!("Many{i}.lua"))).unwrap();
    }
    b.sync();
    println!("B problem: {:?}", b.status().problem);
    println!("B headline: {}", b.status().headline);
    println!("Save with unchanged add-ons: {:?}", b.eng.save_addons(FOLDER).map(|_| ()));
    b.write_addon(&w, "Gamma", "print('gamma')");
    let r = b.eng.save_addons(FOLDER).unwrap();
    b.sync();
    let l = b.listing();
    let s = l.current().1.unwrap();
    println!(
        "after Save add-ons: current settings {} ({} files) settings_id {:?}",
        s.desc.id, s.desc.files, r.settings_id
    );
    println!("B problem after save: {:?}", b.status().problem);
    assert!(s.desc.files >= 13, "the deletion was not shared by Save add-ons");
    assert!(b.status().problem.is_some(), "still stuck");
    a.sync();
    assert!(settings_files(&a) >= 13);
}

/// N2: with the settings folder missing, a conflict publishes an empty Conflict copy and
/// Keep mine makes an empty settings snapshot the group's current settings.
#[test]
fn recheck_n2_keep_mine_with_missing_settings_publishes_empty_current() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    std::fs::remove_dir_all(b.settings()).unwrap();
    b.sync();
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'desktop' }");
    a.sync();
    b.sync();
    let st = b.status();
    println!("B prompt: {:?}", st.prompt);
    println!("B problem: {:?}", st.problem);
    println!("B headline: {}", st.headline);
    let Some(Prompt::SettingsConflict { mine, .. }) = st.prompt else {
        panic!("expected a conflict prompt");
    };
    println!("mine copy files: {}", mine.files);
    b.eng.resolve_settings_conflict(FOLDER, Keep::Mine).unwrap();
    let l = b.listing();
    let s = l.current().1.unwrap();
    println!("current settings after Keep mine: {} files={}", s.desc.id, s.desc.files);
    assert_eq!(s.desc.files, 0);
    a.sync();
    println!("A problem: {:?}; A settings files {}", a.status().problem, settings_files(&a));
}

/// N3: after a crash between the renames, a live folder that appeared before recovery (for
/// example WoW started and wrote settings) is deleted by the rollback, with no copy kept.
#[test]
fn recheck_n3_rollback_discards_a_live_folder_written_after_the_crash() {
    for step in [3usize, 4] {
        let (w, _a, mut b) = two_swap_ready();
        b.eng.crash_at_swap_step(Some(step));
        b.eng.check_now();
        b.eng.tick();
        assert!(b.eng.swap_crashed());
        println!(
            "step {step}: settings live exists after crash: {}",
            b.settings().exists()
        );
        // WoW runs before the app recovers and writes this session's settings.
        b.write_setting(&w, "Session.lua", "SessionDB = 'PLAYED-AFTER-CRASH'");
        let Pc {
            eng,
            inst,
            state_dir,
            ..
        } = b;
        drop(eng);
        let mut b = w.open_pc("Laptop", inst, state_dir);
        b.sync();
        let hits = find_bytes(w.tmp.path(), b"PLAYED-AFTER-CRASH");
        println!("step {step}: copies of the session's settings anywhere: {hits:?}");
        println!("log: {}", b.log_text());
        assert!(hits.is_empty(), "step {step}: the session's settings are gone");
    }
}

fn two_swap_ready() -> (World, Pc, Pc) {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { v = 2 }");
    a.eng.save_addons(FOLDER).unwrap();
    (w, a, b)
}

/// A-14 other branch: the incoming save carries different settings; B's unshared settings are
/// kept as Preserved linked to B's old add-ons, and nothing is lost.
#[test]
fn recheck_a14_incoming_save_with_new_settings_preserves_unshared() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    let first = a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    b.gate.set_running(true);
    b.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'laptop-unshared' }");
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'desktop v2' }");
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    b.gate.set_running(false);
    b.sync();
    let l = b.listing();
    for x in l.of(Kind::Settings) {
        println!(
            "{} role={:?} by {} addons={:?} files={}",
            x.desc.id, x.desc.role, x.desc.computer_name, x.desc.addons, x.desc.files
        );
    }
    let kept = l
        .of(Kind::Settings)
        .iter()
        .find(|x| x.desc.computer_name == "Laptop")
        .expect("B's unshared settings are in the group's history");
    assert_eq!(kept.desc.addons.as_deref(), Some(first.addons_id.as_str()));
    assert!(matches!(kept.desc.role, Role::Preserved | Role::Normal));
    let cur = l.current().1.unwrap();
    assert_eq!(cur.desc.computer_name, "Desktop");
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

fn backup_dirs(b: &Pc) -> Vec<String> {
    let bk = b.inst.variant_dir.join(".wowsync").join("backups");
    std::fs::read_dir(&bk)
        .map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect())
        .unwrap_or_default()
}

/// F3 with a real crash: the process stops at the crash point (one tick, no further work), then
/// restarts. Afterwards the update converges, Undo reaches the old state, no backup is orphaned.
#[test]
fn recheck_f3_apply_crash_single_tick_then_restart() {
    let (_w0, _a0, b0) = two_swap_ready();
    let old = (tree(&b0.addons()), tree(&b0.settings()));
    for step in 0..20usize {
        let (w, _a, mut b) = two_swap_ready();
        b.eng.crash_at_swap_step(Some(step));
        b.eng.check_now();
        b.eng.tick();
        let crashed = b.eng.swap_crashed();
        let mut b = restart(&w, b);
        b.sync();
        let dirs = backup_dirs(&b);
        println!("apply step {step}: crashed={crashed} backups={dirs:?} headline={}", b.status().headline);
        assert_ne!((tree(&b.addons()), tree(&b.settings())), old, "step {step}: converged to new");
        b.eng.undo_last_sync(FOLDER).unwrap();
        assert_eq!((tree(&b.addons()), tree(&b.settings())), old, "step {step}: undo reaches old");
        if !crashed {
            break;
        }
    }
}

#[test]
fn recheck_f3_undo_crash_single_call_then_restart() {
    let (_w0, _a0, b0) = two_swap_ready();
    let old = (tree(&b0.addons()), tree(&b0.settings()));
    for step in 0..20usize {
        let (w, _a, mut b) = two_swap_ready();
        b.sync();
        let new = (tree(&b.addons()), tree(&b.settings()));
        b.eng.crash_at_swap_step(Some(step));
        let r = b.eng.undo_last_sync(FOLDER);
        let crashed = b.eng.swap_crashed();
        let mut b = restart(&w, b);
        b.sync();
        let now = (tree(&b.addons()), tree(&b.settings()));
        let dirs = backup_dirs(&b);
        println!(
            "undo step {step}: crashed={crashed} r={:?} state={} backups={dirs:?} headline={}",
            r.err(),
            if now == old { "old" } else if now == new { "new" } else { "MIXED" },
            b.status().headline
        );
        assert!(now == old || now == new, "step {step}: whole");
        if now == new {
            b.eng.undo_last_sync(FOLDER).unwrap();
            assert_eq!((tree(&b.addons()), tree(&b.settings())), old, "step {step}: undo again reaches old");
        }
        if !crashed {
            break;
        }
    }
}

/// N5: a pending conflict whose group settings disappear (current add-ons with no complete
/// linked settings) is neither shown nor cleared, and still blocks Save and Restore.
#[test]
fn recheck_n5_conflict_with_no_current_settings_blocks_silently() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'desktop' }");
    b.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'laptop!' }");
    a.sync();
    b.sync();
    assert!(matches!(b.status().prompt, Some(Prompt::SettingsConflict { .. })));
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    let r = a.eng.save_addons(FOLDER).unwrap();
    // The settings archive the new save links to is gone (pruned elsewhere / never arrived).
    let l = a.listing();
    let s = l.find(Kind::Settings, r.settings_id.as_deref().unwrap()).unwrap();
    let p = wow_sync_snap::store::Store::new(&a.group_dir(), FOLDER).archive_path(Kind::Settings, &s.desc.archive);
    std::fs::remove_file(&p).unwrap();
    w.advance(2 * 60 * 60 * 1000);
    b.sync();
    let st = b.status();
    println!("B prompt: {:?}", st.prompt.is_some());
    println!("B headline: {}", st.headline);
    println!("B current settings: {:?}", st.current_settings.as_ref().map(|x| &x.id));
    println!("B warnings: {:?}", st.warnings);
    b.write_addon(&w, "Gamma", "print('gamma')");
    let save = b.eng.save_addons(FOLDER);
    println!("B save: {:?}", save.as_ref().map(|_| ()));
    assert!(st.prompt.is_none());
    assert!(matches!(save, Err(wow_sync_snap::SnapError::NeedsChoice(_))));
}
```n
