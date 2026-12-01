# R13-engine: the snapshot engine (`wow-sync-snap`)

Role: implementation, claude-sonnet-5.5. Read [COMMON.md](COMMON.md),
[../PLAN.md](../PLAN.md), `SPEC.md` R-02 to R-14 (version 2) and
`ACCEPTANCE.md` (version 2). SPEC v2 is applied; `SPEC.md` is authoritative.

- **You own:** a new crate `crates/wow-sync-snap`, the workspace
  `Cargo.toml` member list, `wow-sync-adapters` (additions only, unless a
  fix is needed), and `tests/required-cases.toml` entries for the new crate.
- **Do not edit `wow-sync-app`, `wow-sync-core`, `wow-sync-runtime` or
  `wow-sync-proto`.** R13-app deletes the old crates later. Copy (do not
  move) the code you need from them into the new crate, so the app keeps
  building until R13-app rewires it.
- The archive format is the one recorded in
  `docs/runs/run-013/DECISIONS-FOR-REVIEW.md` from R13-spike. Use it as
  recorded; if it proves unworkable, stop and report.

## Step 1: interface first (commit on its own)

Commit the public API of `wow-sync-snap` before the implementation, as
compiling stubs with doc comments (`todo!()` bodies are fine in this commit
only). The orchestrator merges it so R13-app can start. It must cover
everything the app needs, replacing what it now takes from
`wow_sync_runtime` and `wow_sync_core`:

1. **Discovery and setup:** find Dropbox, discover WoW installs and variants
   (copy `variant.rs`, `bpsv.rs` and the install detection from core and
   runtime `discover.rs`), unfamiliar-client guided enrollment (R-02, A-46),
   join or create a group, list groups in a Dropbox folder, change the WoW
   or Dropbox folder, switch group, **Remove computer** (R-03).
2. **Service:** a handle with `start`, `stop` (prompt and bounded: Quit exits
   promptly when idle, says what it is waiting for otherwise, and you report
   the measured time),
   and commands:
   - `save_addons(variant)`;
   - `resolve_settings_conflict(variant, keep)`;
   - `resolve_unsaved_addons(variant, UseShared | SaveMine)`;
   - `restore(variant, settings_snapshot_id)` and `undo_restore`;
   - `undo_last_sync(variant)`;
   - `set_retention(addons, settings)` (minimum 1);
   - `check_now()`;
   - `remove_v04_data()` (explicit only).
3. **Status:** a cheap `StatusSnapshot` per variant: current add-ons and
   settings snapshot (id, computer, time, size), this computer's base,
   "Add-ons changed here — not saved", settings changed, a pending
   conflict or prompt, waiting for WoW to close, waiting for Dropbox,
   "No snapshot yet", the last error, and per-computer status rows. Include a
   `generation` counter that only increases when user-visible status
   changes, so quiet checks never cause a redraw.
4. **History:** list snapshots per variant (kind, computer, time, size,
   link, protected-by-link or conflict flags).
5. **Progress:** events for real work only (publishing, downloading,
   extracting, swapping) with bytes done and total where known. A quiet
   check emits nothing.
6. **Log:** human-readable lines to the existing diagnostic log, one per
   real action, saying what changed (for example "Saved add-ons:
   102 folders, 1.2 GB → snapshot a7f3…").

## Step 2: build

Follow `SPEC.md` R-04 to R-10 exactly. Key points:

### Dropbox layout

- `<Dropbox>\WoW Sync\<group>\v2\<variant>\addons\<id>.<ext>` and
  `<id>.json`, `...\settings\<id>.<ext>` and `<id>.json`,
  `...\computers\<computer>.json`. Choose the exact names; keep them flat
  and few. A snapshot id sorts by creation time and includes the computer
  (for example `20261201T183005Z-ryzenfish-3f2a`).
- The description file holds: kind, id, computer, created time, archive size
  and hash, file count, parent id (settings), linked add-ons id (settings),
  restore-of id (if a restore), and format version.
- Current = the newest snapshot description by id. A restore writes a new
  snapshot (copying or referencing the chosen archives) so newest still wins
  and offline computers follow it (scenario 4).
- Never write to the v0.4 data in Dropbox, except `remove_v04_data()`.

### Publish

- Stream the archive to `<id>.<ext>.tmp`, flush, rename, then write the
  description last (atomically). A reader ignores an archive with no
  description or a mismatched size, and reports "waiting for Dropbox".
- Settings exclusions are exactly R-04: `*.bak`, `*.old`,
  `config-cache.wtf`, `bindings-cache.wtf`, `macros-cache.txt`, and no
  `WTF\Config.wtf` (it is outside `WTF\Account` anyway; test it is never
  touched).
- Never publish while WoW is running on this computer.

### Apply

- Only when WoW is closed, the archive hash matches its description, and
  local settings equal their base (or the R-08 rule applies).
- Extract into a staging folder on the same volume, then swap: rename the
  live folder to the local backup, rename staging into place. Re-check WoW
  is not running immediately before the swap. On any failure, leave the live
  folder as it was.
- Applying settings whose linked add-ons differ from the installed ones
  applies the add-ons first, in the same operation (R-07). If the add-ons
  step fails, the settings are not applied.
- Keep the last 2 replaced states per variant as local backups (R-09);
  `undo_last_sync` swaps the newest back.

### Change detection (quiet)

- Base record per variant: the snapshot id last applied or published, plus
  a size/mtime/path manifest of the folder at that moment.
- A quiet check compares size and mtime only, never hashes or reads file
  content, and never changes the status `generation` unless something
  changed. Idle interval 60 s (Q13-2), plus file-watch events (debounced)
  and WoW closing.
- Settings publish after WoW closes and at start when they differ from the
  base (R-06).

### Conflicts and retention

- Implement R-08 exactly, including publishing this computer's settings
  before asking, and publishing unshared settings linked to the old
  add-ons before a save is applied.
- Two saves close together: the newest completed save is current; the
  other stays in history and the status says so (A-52).
- Retention per R-09 with link and conflict protection. Prune only after a
  successful publish, oldest first, and only snapshots this computer can
  prove are complete. Deletion of a Dropbox file is the only delete the
  engine does in Dropbox.

### Upgrade from v0.4

- Read the v0.4 local `enrollment.json` (and whatever else holds the
  group, variant and computer name) so an upgraded computer keeps its
  group without setup (R-10, A-49). Write v2 state beside it; do not delete
  the v0.4 files.
- Until a group has its first add-ons snapshot: status "No snapshot yet"
  and apply nothing.

### Memory and speed

- Stream archives; never hold an archive or a whole folder in memory.
- Background memory stays within the 100 MiB budget (A-23).

## Tests (offline, synthetic, cross-platform)

One test per SPEC §4 scenario 1–8, plus:

- a half-written archive (no description, wrong size, wrong hash) is never
  applied;
- a failed extract or a WoW start just before the swap leaves the live
  folder unchanged;
- pruning keeps linked add-ons and conflict snapshots;
- restore then an offline peer returns and follows the restore;
- `undo_last_sync` and `undo_restore`;
- a quiet check with no change does not bump `generation` and emits no
  progress;
- settings exclusions; `Config.wtf` untouched;
- the v0.4 enrollment is read and the v0.4 Dropbox data is not written;
- retention minimum 1 is enforced.

Add them to `tests/required-cases.toml` under new IDs such as `A-11:snap`,
following the existing format. Tests that need real Windows paths or WoW
detection go in the `native` tier.

## Measure

On a copy of the owner-size lab (`D:\WoWSyncLab\R13-engine\`), drive the
engine headlessly with two computers and one lab Dropbox. Record in the
evidence: Save add-ons time and archive size, settings publish time, a full
apply time, a quiet check time with no change, and peak memory for each.

## Finish

Follow COMMON.md. Your reply also lists the API commit SHA separately.
