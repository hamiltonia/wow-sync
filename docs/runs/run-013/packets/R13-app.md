# R13-app: rewire the app to snapshot sync and remove the old engine

Role: implementation, claude-sonnet-5.5. Read [COMMON.md](COMMON.md),
[../PLAN.md](../PLAN.md), `SPEC.md` (version 2, especially R-03, R-05 to
R-13) and `ACCEPTANCE.md` (version 2), and the `wow-sync-snap` public API
merged from R13-engine.

- **You own:** `crates/wow-sync-app`, the workspace `Cargo.toml`, deletion of
  `crates/wow-sync-core`, `crates/wow-sync-runtime` and
  `crates/wow-sync-proto`, `tests/required-cases.toml`, `xtask` (only for
  references to deleted crates), `docs/release/v0.5.0.md`, and the version
  numbers.
- **Do not change the `wow-sync-snap` public API.** If you need something
  it lacks, stop and report; the orchestrator routes it to R13-engine. You
  may start against the API commit while the engine implementation is still
  being finished.

## Build

### 1. Rewire

Replace every use of `wow_sync_runtime` and `wow_sync_core` in the app with
`wow_sync_snap` (or `wow_sync_adapters`). Keep the window, tray, setup,
Settings, Log, About, updater and Quit. Keep the existing look.

### 2. Status and tray (SPEC R-12, R-13, A-50)

- The headline and tray show **Syncing…** only while real work runs
  (publishing, downloading, extracting, swapping). A quiet idle check never
  changes the headline, tray icon or tooltip. Redraw only when the engine's
  status `generation` changes.
- Headline states: Up to date · Syncing… (with what and progress) · Waiting
  for WoW to close · Waiting for Dropbox · Add-ons changed here — not saved
  · Needs your choice · No snapshot yet — press Save add-ons on the computer
  whose add-ons are right · Problem (with the reason).
- The main page shows, per variant: the current add-ons and settings
  snapshot (who, when, size), this computer's state, and the last few real
  actions in plain words.

### 3. Actions

- **Save add-ons** in the window and the tray, on every computer (R-05),
  with a short confirmation that says what will be saved.
- **History** page: snapshots per variant (kind, computer, time, size,
  linked add-ons, protected flags). **Restore** a settings snapshot with its
  linked add-ons, with a confirmation that says every computer will follow.
  **Undo restore**.
- **Undo last sync on this computer** (R-09).
- Prompts for the R-08 cases: settings conflict (both copies listed, newer
  preselected) and unsaved add-ons (use shared, or save mine).
- **Computers** page: each computer's last report and age, never described
  as current when stale; **Remove computer** (R-03).
- **Settings:** WoW folder, Dropbox folder, group (view, switch, list
  existing groups), retention numbers (minimum 1), start with Windows, and
  **Remove old v0.4 data from Dropbox** (explicit, with a confirmation that
  names what will be removed).
- **Log** page keeps showing the live diagnostic log.

### 4. Remove the old model

- Delete the pages and code for per-add-on conflicts, release choice,
  rejected releases, settings exceptions, master selection, pushes and
  pause. Delete `wow-sync-core`, `wow-sync-runtime` and `wow-sync-proto`
  from the workspace.
- Required cases (this packet authorises retiring them): remove the
  `[[case]]` entries whose tests lived only in the deleted crates. Re-point
  any case whose test moved to `wow-sync-snap` (for example variant and
  enrollment tests). List every removed case ID and the reason ("retired by
  SPEC v2, D-35/D-36") in `tests/RETIRED-CASES.md`, and add new required
  cases for the app behaviour you add.
- Grep the repository for remaining references to the deleted crates
  (`xtask`, CI workflows, `deny.toml`, docs that describe build commands)
  and fix the build-relevant ones. Report doc references you left.

### 5. Version and release notes

- Set every crate version and the app version to `0.5.0`.
- Write `docs/release/v0.5.0.md` for players, in plain words: what changed
  (snapshots, Save add-ons, automatic settings, History and Restore, Undo),
  what to do after upgrading (press **Save add-ons** once on the computer
  whose add-ons are right), and that old v0.4 data is left alone until
  removed from Settings. Follow the style of `docs/release/v0.4.1.md`.

## Tests

- Model tests: a quiet check does not change the headline or tray state;
  each headline state from a status snapshot; the "No snapshot yet" state.
- The prompts select the documented defaults (newer settings preselected).
- Retention input refuses values below 1.

## Run it

Build and launch the app against two lab computers in
`D:\WoWSyncLab\R13-app\` with `--dev --install --state --provider`. Walk
scenarios 1, 2, 3 and 8 through the GUI, and record what you saw (text of
the headline, tray tooltip, prompts) in the evidence. Leave one computer idle
for 10 minutes and record that the tray did not change.

## Finish

Follow COMMON.md.
