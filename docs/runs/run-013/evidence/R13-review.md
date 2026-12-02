# R13-review: data-safety review of the snapshot engine and app

Reviewer: R13-review (data safety), Copilot CLI sub-agent, model opus.
Packet: [../packets/R13-review.md](../packets/R13-review.md).
Scope: `crates/wow-sync-snap` and the rewired `crates/wow-sync-app` on `main`
at `5f33048`, compared with `195d95e`
(`git diff 195d95e..5f33048 -- crates`).
Worktree: `D:\GitHub\wow-sync.worktrees\R13-review`, branch `run013/R13-review`.

## Method

- Read every source file of `wow-sync-snap` (archive, engine, eval, ops, store,
  desc, manifest, state, util, layout, setup, variant, service, status) and the
  app's `backend.rs` and `app.rs` command, quit and prompt paths.
- Read SPEC v2, ACCEPTANCE v2, PLAN, DECISIONS-FOR-REVIEW, R13-engine and
  R13-app evidence, `tests/RETIRED-CASES.md` and `tests/required-cases.toml`.
- Proved the main findings with scratch tests in a copy of `5f33048`
  (`git archive`) at `D:\WoWSyncLab\R13-review\repo`, file
  `crates\wow-sync-snap\tests\zz_review.rs` (reproduced in the appendix). They
  use the crate's own two-computer harness (`tests/common/mod.rs`), all in
  temporary folders. No code was changed in the repository.

Command and result (Windows 11, x86_64, debug build):

```
cd D:\WoWSyncLab\R13-review\repo
cargo test -p wow-sync-snap --test zz_review -- --nocapture --test-threads=1
test review_keep_theirs_applies_settings_over_unlinked_addons ... ok
test review_missing_settings_folder_is_published_empty_and_applied_by_peers ... ok
test review_settings_after_undo_are_linked_to_addons_not_installed_here ... ok
test review_stale_conflict_blocks_save_and_restore_without_prompt ... ok
test result: ok. 4 passed; 0 failed
```

Each test asserts the **faulty** behaviour, so "ok" means the defect is
present. Relevant printed lines:

```
B prompt after A's save: None
B headline: Up to date.
B save_addons: Err(NeedsChoice("Choose what to do about the settings conflict first."))
B restore: Err(NeedsChoice("Choose what to do about the settings conflict first."))
current settings 20270115T080002Z-laptop-395d from Laptop with 0 files
A settings files after sync: []
B's base add-ons Some("20270115T080000Z-desktop-9092"); published settings
  20270115T080005Z-laptop-51d1 by Laptop linked to Some("20270115T080002Z-desktop-76ab")
B settings now: Some("AlphaDB = { who = 'desktop v2' }")   (add-ons still the old ones)
```

## Summary

| Severity | Count | Findings |
|---|---|---|
| blocker | 1 | F1 |
| major | 4 | F2, F3, F4, F5 |
| minor | 9 | F6 – F14 |

## Findings

### F1 (blocker) — A settings conflict overtaken by a new save locks Save add-ons and Restore, with no prompt and an "Up to date" headline

- Where: `crates/wow-sync-snap/src/eval.rs:238-257` (a new add-ons snapshot is
  applied before the conflict is looked at), `eval.rs:288-293` (the prompt is
  shown only while `conf.theirs` is still the group's current settings),
  `ops.rs:27-30` and `ops.rs:375-378` (Save and Restore refuse while
  `vs.conflict` is set), `ops.rs:356` (the only place `conflict` is cleared is
  `resolve_settings_conflict`).
- Scenario (proved, `review_stale_conflict_blocks_save_and_restore_without_prompt`):
  Desktop and Laptop both change settings; Laptop gets the conflict prompt and
  the user does not answer yet. Desktop then presses **Save add-ons**. On
  Laptop's next check the new add-ons and settings are applied (Laptop's copy
  is already in history as the Conflict snapshot), the prompt disappears and the
  headline reads "Up to date." But `vs.conflict` is still set, so **Save
  add-ons** and **Restore** on Laptop fail forever with "Choose what to do
  about the settings conflict first." and the GUI has nothing to choose. The
  stale Conflict snapshot is also kept from pruning forever (`prune` keeps
  unresolved conflicts). The only exits are an unrelated future conflict or
  leaving the group; violates R-13 / A-26 ("supported recovery through the GUI")
  and R-12 (headline claims up to date while core actions are refused).
- Fix: when the group's current settings are no longer `conf.theirs` (a later
  save or settings snapshot superseded it), clear `vs.conflict` and mark the
  Conflict copy resolved (it stays in history; tell the user "Your settings
  from <time> are in History"), or keep showing the prompt against the new
  current settings. Do not let `save_inner`/`restore_inner` refuse on a
  conflict the status does not show. Add a regression test for exactly this
  sequence.

### F2 (major) — A missing or emptied `WTF\Account` is published automatically as an empty settings snapshot and wipes every computer's settings

- Where: `engine.rs:304-321` (`changed()`: a missing root walks to an empty
  manifest which differs from the base), `eval.rs:336-337`
  (`if s_changed && wow_closed { publish_settings }`), `eval.rs:362-377`
  (publishes whatever the walk found, with no zero-file guard; contrast the
  Preserved path at `engine.rs:600` which requires `m.files() > 0`).
- Scenario (proved, `review_missing_settings_folder_is_published_empty_and_applied_by_peers`):
  Laptop's `WTF\Account` disappears — the common Blizzard troubleshooting step
  "rename the WTF folder", a disk/permission problem, or the crash window in F3.
  Within one check Laptop publishes a 0-file settings snapshot as the group's
  current settings, and Desktop applies it: Desktop's `WTF\Account` is emptied.
  Every computer follows. The data is recoverable through History/Undo, but it
  is a silent group-wide destructive change no person asked for (R-06 intends
  "settings changed during play", R-08 "never silently lose").
- Same root for add-ons: a missing `Interface\AddOns` shows "Add-ons changed
  here — not saved", and one Save publishes an empty add-ons snapshot; with an
  arriving save it raises the unsaved prompt whose "Save mine" also publishes
  empty. Less severe because a person must press a button, but the prompt does
  not say the folder is missing.
- Fix: treat "live root missing" and "non-empty base → zero files" as a
  condition that needs a person: do not auto-publish, show "Your settings
  folder is missing/empty — Restore it from the group / Share the empty
  state", and never auto-apply a 0-file settings snapshot over a non-empty
  folder without confirmation. Add tests for both kinds.

### F3 (major) — No crash journal for the two-rename swap; a crash between the renames leaves the live folder missing, then F2 publishes it

- Where: `engine.rs:633-655` (rename live → `.wowsync\backups\<op>-<kind>`,
  then staging → live), `engine.rs:674-723` (backups and bases recorded only
  after all swaps), `engine.rs:617` and `engine.rs:798` (`clean_staging` at the
  next apply deletes every staging folder), `engine.rs:316-317` (a missing or
  unreadable base manifest counts as "changed").
- Scenarios (by code reading; the effect of the first one is what F2 proves):
  1. Power loss / kill after the first rename: `WTF\Account` (or `AddOns`) is
     absent. Next start: settings → F2 publishes empty to the group; add-ons →
     "changed here". The complete backup sits in `.wowsync\backups` but is not
     in `vs.backups`, so **Undo last sync** cannot reach it, `trim_backups`
     never removes it (up to ~3 GB leaked per crash), and the complete staged
     copy is deleted by `clean_staging` on the next apply.
  2. Crash after both renames but before `set_vstate`: the new data is live but
     the base is the old one, so settings look locally changed → a spurious
     Conflict copy and prompt, or a republish; add-ons → spurious unsaved
     prompt. The backup is again unrecorded.
  3. Multi-kind swap where the settings rename fails after add-ons succeeded:
     rollback at `engine.rs:657-667` ignores errors; if it fails, add-ons are
     new, settings old (R-07) and the add-ons backup is unrecorded.
  4. App quit: `be.stop(5 s)` followed by `cx.quit` (app.rs quit path) can end
     the process inside these windows on a slow disk.
- A-22 requires "inject crash … at durable mutation transitions … next start
  reports/reconciles the actual state"; no test exercises it (see F5).
- Fix: before the first rename write a small journal in the state dir
  (`op`, kinds, live/backup/staging paths, target bases). On open, before any
  check: if live is missing and the backup exists, put the backup back (or
  finish the swap if staging is complete and hash-verified), then record the
  backup in `vs.backups` and delete the journal. Do not let `clean_staging`
  delete a staging folder named by a journal. Add crash-slot tests at each
  step.

### F4 (major) — After Undo last sync, this computer's settings are published linked to add-ons it does not have (R-07)

- Where: `eval.rs:336-337` and `eval.rs:362-377` (`publish_settings(vc, l, a)`
  links to the group's current add-ons `a`), while after undo
  `vs.declined_addons == a.archive` and the computer runs its previous add-ons.
- Scenario (proved, `review_settings_after_undo_are_linked_to_addons_not_installed_here`):
  Desktop saves add-ons v2; Laptop applies and uses **Undo last sync** (the
  documented answer to a bad release) and is back on v1. Laptop plays and its
  settings change. Laptop publishes them linked to **v2**, and they become the
  group's current settings. Every other computer now applies settings written
  by v1 over v2, which is the exact mismatch R-07 forbids; Laptop's own base is
  v1. (On Laptop the declined state hides the conflict.)
- Fix: while `declined_addons` is set, either do not publish settings
  automatically (show "Settings not shared while you use older add-ons") or
  publish them linked to `vs.addons_base` (the add-ons actually installed) so
  `Listing::current` does not pick them as current with v2. Test both.

### F5 (major) — Required coverage: several SPEC v2 acceptance rows have neither a test nor an R13-check item; retired `*:core` cases include behaviour that still exists

- Focus 11 asked that retired cases are only for deleted behaviour and that
  every v2 row has a test or an R13-check item. Not met for:
  - **A-22** (crash, disk full, permission failure, restart at durable
    transitions): `A-22:core` (22 tests) and the executor crash tests in
    `R4-core-contracts:executor-v2-and-ledger-writers` were retired; there is
    no `wow-sync-snap` crash/restart test and no R13-check item. The behaviour
    (swap recovery) still exists and is defective (F3).
  - **A-14, second half** (a save arrives with unpublished settings: they are
    published as Preserved linked to the old add-ons first, and the user is
    told): no snap test asserts a `Role::Preserved` snapshot; R13-check item 1
    names only the two prompts.
  - **A-36** (incompatible/newer shared data, stale app): `newer_format`
    refusal has no snap test and no check item.
  - **A-17** (low storage → needs-help rather than destructive pruning;
    exceptions visible and returning to depth): no test, no check item.
  - **A-19 failure half** (restore with different linked add-ons; a failure
    leaves the prior state intact): only the success path is tested.
  - **A-03** (case/Unicode account identities mirror as-is): no snap test.
  - **A-25** (Activity/History names what, who, when, next action, no ids):
    no snap/app test.
  - R-02/A-46 is the known item assigned to R13-fix1 and is not repeated here.
- Also: `A-20:core`, `A-21:core`, `A-23:core`, `A-24:core` and `A-04:core` were
  retired as "core crate deleted" while their rows are kept in v2; the
  `R13-engine:*` cases cover them only partly (A-20 three-replica
  reorder/duplicate delivery, A-21 updater idle/active, A-24 late
  acknowledgement are not exercised).
- Fix: add `A-22:snap` (crash slots, after F3), `A-14:snap` (Preserved
  publish), `A-36:snap` (newer format refused, nothing written), `A-19:snap`
  (failure leaves prior state), and either tests or explicit R13-check items
  for A-17, A-03, A-25; record in `RETIRED-CASES.md` which v2 case replaces
  each retired `*:core` case.

### F6 (minor) — Keep theirs applies the group's settings without their linked add-ons when a save arrived after the conflict

- Where: `ops.rs:345-348` (`Keep::Theirs` → `apply(..., None, Some(&s), ...)`,
  settings only); `Keep::Mine` (`ops.rs:322-333`) links to current `a` even if
  this computer's add-ons differ.
- Scenario (proved, `review_keep_theirs_applies_settings_over_unlinked_addons`):
  Laptop has a pending conflict; Desktop saves add-ons v2 with settings; the
  user clicks Keep theirs before the next check. Laptop's settings become the
  v2-era settings while its add-ons are still v1, until the next check applies
  v2 (or forever if WoW is started in between / the user declines). R-07.
- Fix: resolve through `apply_current_state` (add-ons first when the linked
  archive differs from the add-ons base), as the automatic path does.

### F7 (minor) — A description's `archive` field is not validated; pruning can delete a `*.tar.zst` outside the group folder

- Where: `store.rs:185-191` (validates the description's file name and `id`,
  not `archive`), `store.rs:109-111` (`archive_path` joins `archive`),
  `ops.rs:643-644` (`delete_archive(kind, &g.desc.archive)`).
- Scenario (code reading): a damaged or hostile description in the shared
  folder with `"archive": "..\\..\\..\\Something"` is listed (incomplete, so
  never extracted — good), and once it is older than retention, prune deletes
  `<kind dir>\..\..\..\Something.tar.zst`. A-23 asks for no unauthorized write.
- Fix: require `parse_id(&d.archive).is_some()` when listing (treat others as
  unreadable), and assert it in `archive_path`.

### F8 (minor) — Crashed or interrupted publishes leave `<id>.tar.zst.tmp` in Dropbox forever

- Where: `store.rs:113-115` (temp inside the shared kind dir),
  `store.rs:182,211-212` (temps only set `arriving` for an hour), no cleanup in
  `prune`.
- Scenario: a save killed mid-compression leaves up to ~3 GB in Dropbox that
  every computer downloads and nobody removes; it also holds "Waiting for
  Dropbox" on all peers for an hour. A-51 (file count bounded by retention).
- Fix: prune this computer's own `*.tmp` (key in the name) when no operation is
  running, and anyone's older than e.g. 24 h; or stage the temp in the local
  state dir and copy-then-rename.

### F9 (minor) — Concurrent prune on one computer can delete an archive another computer just referenced

- Where: `ops.rs:576-650` (keep set computed from locally delivered
  descriptions only).
- Scenario: Laptop restores an old settings snapshot (new description refers to
  an old archive) or publishes a Preserved copy linked to old add-ons; before
  that description syncs to Desktop, Desktop prunes and deletes the old
  archive. Laptop's restore is then "incomplete" forever; after `INFLIGHT_MS`
  every computer silently falls back to the previous current state (restore
  lost without a message).
- Fix: do not delete archives younger-than-N-hours-referenced, i.e. only prune
  archives whose last *reference* change is older than `INFLIGHT_MS`; or let
  only the computer that published a snapshot prune it; and surface "restore
  could not complete: snapshot was removed" when a ref is permanently missing.

### F10 (minor) — The v0.4 removal confirmation does not name what is removed

- Where: `crates/wow-sync-app/src/app.rs:955-962`;
  `crates/wow-sync-snap/src/setup.rs:198-206` deletes the whole
  `<Dropbox>\WoWSync` folder.
- Scenario: the text says "Remove the old v0.4 data from Dropbox?" — it does
  not show the folder path, that it removes **every** v0.4 group in that
  Dropbox (not only this group), or that a computer still on v0.4.1 loses its
  sync. Focus 7 and R13-check item 6 require the removal to name what it
  removes.
- Fix: show the folder path, the v0.4 groups found and their sizes, and warn
  if any v0.4 peer status was updated recently.

### F11 (minor) — Upgrade maps v0.4 groups by display name, skips checks and leaves the computer invisible until the first save

- Where: `setup.rs:660-719` (`migrate_v04`), `eval.rs:546-549`
  (`write_status_file` returns while the group folder does not exist).
- Scenarios: two v0.4 groups whose names reduce to the same
  `safe_folder_name` become one v2 group; the duplicate-name and product
  checks of a normal join are skipped; no `computers\<key>.json` is written,
  and because the group folder does not exist yet, upgraded computers do not
  appear to each other ("No snapshot yet" names no computer to press Save on)
  until someone saves.
- Fix: map by the v0.4 group id (store it), run the join checks, and create the
  v2 group folder plus status file during migration (still without touching
  v0.4 data).

### F12 (minor) — Staging and backups are written beside the game folders, outside the approved write set

- Where: `vc.work_dir()` = `<install>\<variant>\.wowsync` (engine.rs:615-634).
- Focus 8 lists `Interface\AddOns`, `WTF\Account`, app state and the group's
  Dropbox folder. `.wowsync` holds staging plus two full backups per kind
  (~2 × 3 GB on the owner lab). It is needed for same-volume renames, but it is
  undocumented in SPEC/USAGE and not cleaned on leave/uninstall.
- Fix: document it (SPEC boundaries, USAGE, uninstall notes), remove it on
  leaving the group, and show its size in Settings.

### F13 (minor) — Hash then reopen: the archive is verified and then opened again for extraction

- Where: `engine.rs` `extract_all` / apply path (hash pass, then a second
  open for extract).
- Scenario: Dropbox replaces the file between the two opens (a newer upload
  with the same name is not expected, but a damaged re-sync is); the extracted
  bytes are not the verified bytes. Guarded partly by archive structure checks.
- Fix: hash while extracting into staging and refuse the swap if the digest
  differs (single pass also halves read time).

### F14 (minor) — Reserved-name and identity edge cases

- `archive.rs:44` reserved list lacks `CONIN$`, `CONOUT$` and the superscript
  `COM¹-³`/`LPT¹-³` forms Windows also reserves (A-23 cross-platform names).
- `setup.rs` `clear_local_state` uses the raw variant folder rather than the
  file-safe name used to create the state files, so some names leave stale
  state behind.
- Fix: extend the list; use the same name function in both places.

## Known items (assigned to R13-fix1, not counted)

R-02/A-46 variant tests not ported; no save progress during read/compress; own
computer shows "Not heard from yet"; simultaneous first start creates two
groups; missing tests for two late app fixes; architecture docs prose. Nothing
seen here makes these worse, except that F11's missing status file makes the
"Not heard from yet" and two-groups symptoms more likely right after upgrade.

## Areas checked and found sound

1. **Apply/swap (except F3):** archive hash and size checked before any
   extraction; extraction only into `staging-<op>` on the same volume; the WoW
   gate is re-checked immediately before the first rename; on rename failure
   the live folder is restored; locked files are retried and then leave live
   intact (`snap_failed_extract_leaves_live_folders_unchanged`,
   `snap_wow_starting_just_before_the_swap_leaves_live_unchanged` pass).
2. **Linking (except F4, F6):** the automatic path applies linked add-ons and
   settings in one operation; `Listing::current` only pairs settings whose
   linked archive is the current add-ons archive.
3. **No loss:** a settings conflict publishes this computer's copy (Role
   Conflict) before the prompt; unshared settings are published as Preserved
   before a save is applied (`engine.rs:596-607`) and on first join; unsaved
   add-ons go to the local backup; two close saves: newest wins, the other is
   reported superseded (A-52 test).
4. **Retention/pruning (except F8, F9):** minimum 1 enforced in both the
   service and prune; current, `restored_over`, unresolved conflicts and their
   `conflict_with`, and add-ons linked from kept settings are kept; prune skips
   while anything is arriving or a newer format is present; an archive is
   deleted only when no remaining description refers to it.
5. **Publish integrity:** temp → rename → atomic description; readers need a
   parseable description whose id matches its name and an archive of the
   described size; incomplete snapshots younger than an hour block decisions;
   newer formats are refused, not overwritten.
6. **Restore/undo (except F4, F9):** restore publishes new references, offline
   peers follow by newer id (scenario 4 tests); undo keeps the displaced state
   as a new backup; undo restore returns the group to what it replaced.
7. **Upgrade (except F10, F11):** v0.4 enrollment is read without setup; v0.4
   Dropbox data is never written outside the explicit removal; removal checks
   it is a real v0.4 folder (not a link) first.
8. **Boundaries (except F7, F12, F14):** `WTF\Config.wtf` and settings
   exclusions are never synced or touched; extraction rejects traversal,
   absolute paths, backslashes, drive prefixes, links/non-regular entries,
   case duplicates, and file/byte surpluses; `create_new` everywhere in
   staging.
9. **Quiet checks:** idle checks walk names/sizes/mtimes only; status and the
   peer file change only on a real change (plus an hourly heartbeat).
10. **Resources:** streaming with 256 KiB buffers for hash, tar, zstd and
    copy; no whole-archive buffers; manifests are proportional to file count,
    not bytes.
11. **Service:** one mutex serializes operations and checks; cancellation is
    honoured before the swap; a running operation is not interrupted mid-swap
    by a check.

## Appendix: scratch tests used as evidence

`D:\WoWSyncLab\R13-review\repo\crates\wow-sync-snap\tests\zz_review.rs`
(uses the crate's `tests/common/mod.rs`; add to the crate as regression tests
after inverting the assertions):

```rust
mod common;
use common::*;
use wow_sync_snap::{Keep, Kind, Prompt, SnapError};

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
    assert!(matches!(b.status().prompt, Some(Prompt::SettingsConflict { .. })));
    (w, a, b)
}

#[test] // F1
fn review_stale_conflict_blocks_save_and_restore_without_prompt() {
    let (w, mut a, mut b) = conflict_at_b();
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    assert!(b.status().prompt.is_none());
    b.write_addon(&w, "Gamma", "print('gamma')");
    b.sync();
    assert!(matches!(b.eng.save_addons(FOLDER), Err(SnapError::NeedsChoice(_))));
    let s_old = b.listing().of(Kind::Settings)[0].desc.id.clone();
    assert!(matches!(b.eng.restore(FOLDER, &s_old), Err(SnapError::NeedsChoice(_))));
}

#[test] // F2
fn review_missing_settings_folder_is_published_empty_and_applied_by_peers() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    std::fs::remove_dir_all(b.settings()).unwrap();
    b.sync();
    let l = b.listing();
    let s = l.current().1.unwrap();
    assert_eq!(s.desc.computer_name, "Laptop");
    assert_eq!(s.desc.files, 0);
    a.sync();
    assert!(tree(&a.settings()).keys().all(|k| k.ends_with('/')));
}

#[test] // F4
fn review_settings_after_undo_are_linked_to_addons_not_installed_here() {
    let (w, mut a, mut b) = two();
    seed(&w, &a);
    let first = a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    let second = a.eng.save_addons(FOLDER).unwrap();
    b.sync();
    b.eng.undo_last_sync(FOLDER).unwrap();
    b.sync();
    assert_eq!(b.status().base_addons.as_deref(), Some(first.addons_id.as_str()));
    b.write_setting(&w, "Alpha.lua", "AlphaDB = { made_with = 'v1' }");
    b.sync();
    let l = b.listing();
    let s = l.current().1.unwrap();
    assert_eq!(s.desc.computer_name, "Laptop");
    assert_eq!(s.desc.addons.as_deref(), Some(second.addons_id.as_str()));
}

#[test] // F6
fn review_keep_theirs_applies_settings_over_unlinked_addons() {
    let (w, mut a, mut b) = conflict_at_b();
    let before = tree(&b.addons());
    a.write_addon(&w, "Alpha", "print('alpha v2')");
    a.write_setting(&w, "Alpha.lua", "AlphaDB = { who = 'desktop v2' }");
    a.eng.save_addons(FOLDER).unwrap();
    b.eng.resolve_settings_conflict(FOLDER, Keep::Theirs).unwrap();
    let alpha = tree(&b.settings()).into_iter()
        .find(|(k, _)| k.ends_with("Alpha.lua"))
        .map(|(_, v)| String::from_utf8_lossy(&v).to_string());
    assert_eq!(alpha.as_deref(), Some("AlphaDB = { who = 'desktop v2' }"));
    assert_eq!(tree(&b.addons()), before);
}
```
