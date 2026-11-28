# R12-review: independent safety review of run-012

- Reviewer: R12-review. This is a read-only review. No product code was changed.
- Scope: `git diff e176d75..main` (main `976e863`), reviewed in worktree
  `D:\GitHub\wow-sync.worktrees\R12-review`, branch `run012/R12-review`.
- Method:
  - Read the diff against the packet focus areas: Q12-1 object trust, quit safe points,
    computer/group operations, and the Log tab, plus the tray and quit wiring.
  - Confirmed suspected bugs with throwaway e2e tests in
    `crates/wow-sync-runtime/src/e2e.rs`, using synthetic labs only.
  - Those tests were reverted and are **not** committed. Both throwaway tests **failed**, which
    confirms findings F-1 and F-2.
- Not run: the full test suite and real-machine or Dropbox scenarios. Those are outside this
  packet.

## Summary

| Severity | Count |
|---|---|
| critical | 0 |
| major | 2 |
| minor | 3 |
| note | 4 |

## Findings

### F-1 (major): a same-size corrupt shared object is never repaired, so the group never converges

- **Location:**
  - `crates/wow-sync-adapters/src/provider.rs:210` (`probe_object`).
  - `:241`: `None => Ok(ObjectProbe::Ok)`, so an object with no cache history is trusted on its
    length alone.
  - `:33`: the `VERIFIED` cache is an in-process static. It is empty after every restart.
- **Scenario:**
  1. A blob in the shared folder is corrupted but keeps its size. Causes include disk or
     sync-client corruption, a Dropbox restore, or a peer's partial overwrite that kept the
     mtime.
  2. The publisher has a good local copy. Its `check_published` trusts the object, because the
     length matches and there is no history, or because the cached (size, mtime) matches.
  3. The publisher never re-uploads the object.
  4. Every peer fails its apply on every pass with "the downloaded copy of Alpha did not verify;
     nothing was changed".
- **Safety:** holds. The apply-time hash check rejects the object and nothing is installed.
- **Liveness:** lost permanently. Only a content change to the add-on would fix it.
- **Regression:** the pre-run M-05 path re-hashed and repaired such a copy.
- **Q12-1:** the default asked for a size+mtime cache as a *second* check. With no history, it
  is now the only check, and the check is size alone.
- **Evidence:**
  - Throwaway test `zz_review_corrupt_same_size_blob_is_never_repaired`:
    1. A publishes Alpha.
    2. The blob's bytes are flipped while its size and mtime are kept.
    3. A syncs again, then B syncs.
    4. The blob stays corrupt. B reports "did not verify" on every pass.
  - The existing unit test `probe_trusts_length_but_rereads_after_a_change_and_never_hashes_otherwise`
    also shows that a corrupted same-size object with no history returns `Ok`.
- **Suggested fixes (any one):**
  - Make the verified cache persistent and hash once when an object has no history.
  - Re-hash, then repair, objects that peers report as `StagedMismatch` / did-not-verify. This
    can use the published apply report.
  - Add a bounded rolling re-verification.
- **Suggested test:**
  1. Corrupt a blob, keeping its size and mtime.
  2. Clear the in-process cache, as on a restart.
  3. Publish from A.
  4. Assert that the blob is repaired, or that B converges within N passes.

### F-2 (major): changing the WoW folder on the settings master publishes the new folder's saved settings to the group

- **Location:**
  - `crates/wow-sync-runtime/src/computer_group.rs:206` (`change_wow_folder`). It resets no
    per-group settings state (`settings-local-{group}` captures or epoch).
  - `crates/wow-sync-runtime/src/settings_cycle.rs:1285` then treats
    `live != captures.first()` as a session-end change and auto-publishes it.
  - `crates/wow-sync-app/src/computer_group.rs:~115-141` (confirm card). The card warns about
    nothing beyond "Your add-ons stay in the group…".
- **Scenario:**
  1. The settings master points WoW Sync at another install of the same variant, for example
     an old backup copy, whose SavedVariables differ.
  2. The client is recognised, so no guided confirmation is required
     (`needs_guided_confirmation: false`).
  3. On the next pass, the backup's settings are published as if they were a play-session
     change.
  4. Every peer then gets its settings replaced.
- **Rules affected:**
  - This is neither a play-session capture (R-07) nor an explicit push (R-08).
  - The user was never told settings would be broadcast.
  - Recovery copies on the peers probably preserve the old data, but the group-wide overwrite
    is unintended.
- **Evidence:** throwaway test `zz_review_master_folder_change_settings` (a settings pair with
  A as master).
  1. A changes folder to an install whose `Alpha.lua` holds `AlphaDB = { OLD_BACKUP = true }`.
  2. A syncs, then B syncs.
  3. B's live `Alpha.lua` was replaced by the OLD_BACKUP content. The test expected it unchanged.
- **Not affected:** the add-on removal baseline. Its `dir_identity` includes `install_root`, so
  no spurious uninstalls were published.
- **Suggested fixes:**
  - On a folder change, start a fresh settings epoch, as activation does: treat the new
    folder's live settings as a baseline, not as a change.
  - Or require an explicit, warned choice: "use this folder's settings for the group" versus
    "take the group's settings".
- **Suggested test:** as in the evidence. After a master folder change, B's settings must be
  unchanged until the user makes an explicit push.

### F-3 (minor): apply stops between packages for any UI command, not only Quit

- **Location:**
  - `crates/wow-sync-runtime/src/effects.rs:594` (`should_stop`) uses `check_yield`
    (`:187`), and so `ScanCtl::cancelled()`. That includes `interrupt.pending` while the
    interrupt is armed.
  - The app arms the interrupt for the whole `sync_once` (`crates/wow-sync-app/src/backend.rs:1397-1419`).
  - `App::send` sets `command_pending` for every command except SyncNow and QuitWhenSafe
    (`crates/wow-sync-app/src/app.rs:563-569`). This includes `ComputerCmd::Refresh` when the
    user opens App settings.
- **Scenario:**
  - While the user clicks around during a large apply, each pass installs one package and then
    stops.
  - A package with several folders can be cut off at `idx>0` again and again, which risks
    starvation.
  - The stopped packages appear as `Skipped(NotAvailableYet{missing:[]})`, which reads as "not
    available yet" in report lines and in the published apply report. That is misleading.
- **Safety:** holds. Stops happen only before commit, staging is cleaned up and nothing is left
  half-installed.
- **Suggested fix:** give the quit-only stop its own flag (`abort_reads`/quit), or report the
  stop as a distinct "postponed" outcome.
- **Suggested test:** with a pending, non-quit interrupt during a three-package apply, all three
  packages install in one pass.

### F-4 (minor): the Log tab shows absolute paths outside the user profile

- **Location:**
  - `crates/wow-sync-app/src/diag_log.rs:141` (`redact`) only replaces `%USERPROFILE%` with
    `~`.
  - New lines in this run log absolute paths:
    - `crates/wow-sync-app/src/app.rs:1191`: "computer and group: checking {install root}".
    - The `log_warn` "… {} is not a game folder" line.
    - The Dropbox-folder chosen line.
  - The Log tab (`log_tail.rs`) shows the file as-is and adds no filtering of its own.
- **Scenario:** a game folder such as `D:\Games\World of Warcraft` or a custom Dropbox path
  appears verbatim in the Log tab and in "Copy". The packet's privacy bar is "no absolute
  paths".
- **Context:** similar pre-existing lines exist (`main.rs` "Dropbox found: …"). This is a
  partial regression rather than a new class.
- **Not affected:** account and character names. No new log line in the diff includes WTF
  relative paths.
- **Suggested fix:** log folder roles ("the chosen game folder") or redact configured roots
  (install root, Dropbox root) the same way as the profile.
- **Suggested test:** after `init` with a non-profile install root, a "checking" line contains
  no drive-letter path.

### F-5 (minor): the WoW-running gate for a folder change checks only the current folder

- **Location:** `crates/wow-sync-runtime/src/computer_group.rs:206`. `require_game_closed`
  observes the configured variant directory, not the target folder.
- **Scenario:** WoW is running from the *new* folder while the user changes to it. The change
  is allowed.
- **Safety:** holds. The sync pass's own activity gate (`activity.rs` observes `variant_dir` per
  call) blocks writes to the new folder on the next pass.
- **Suggested test:** with activity "running" for the target folder, the change is refused or
  the first pass after it is held.

### F-6 (note): leaving a group as its settings master gives no warning

- **Location:** `crates/wow-sync-runtime/src/computer_group.rs:339` (`switch_group`) and the
  app's switch confirm card.
- **Scenario:** the old group loses its settings authority silently. SPEC R-03 requires
  surfacing an absent authority, and the remaining peers do so, but the leaving user is not
  told.
- **Suggested fix:** add a line on the confirm card.

### F-7 (note): a failed archive after retirement leaves a retired computer still on the old group

- **Location:** `computer_group.rs:426` (`archive_group_records`) runs after Retire.
- **Scenario:** on failure, `enrollment.json` is kept and the computer is retired. A retry works
  because NotAllowed→Retired continues, so this is recoverable.
- **Suggested test:** inject an archive failure, then retry the switch.

### F-8 (note): the activity log stores absolute folder paths

- **Location:** `computer_group.rs:244` and `:332` ("Game folder changed to {path}" and
  "Dropbox folder changed to {path}").
- **Exposure:** local only.
  - `diag.rs:315-322` exports only the activity kind and time, never the text, so diagnostic
    reports stay clean.
  - The local Activity view shows the text, which is acceptable for local display.

### F-9 (note): the provider-folder check accepts a stale copy of the group folder as the same group

- **Location:** `check_provider_folder` in `crates/wow-sync-runtime/src/computer_group.rs`.
- **Scenario:** a stale backup copy of the Dropbox group folder is accepted as `SameGroup`.
- **Safety:** holds. `next_seq` is bumped, so no state record is overwritten and the ordinary
  convergence rules apply.
- **Note:** this is documented behaviour. `list_groups` member counts include retired
  computers, which is also documented.

## Checked and found sound

### Object trust and apply integrity
- **Apply-time hash check intact:**
  - `effects.rs` `stage_folder` (~618-650) verifies sha256 and size per file.
  - Core compares `tree_of` before commit.
- **No half-written own object:** `put_stream` writes a temp file, calls `sync_all`, verifies
  the hash, then renames atomically. The verified cache is recorded only after the write.
- **Wrong size:** maps to `Replace`.
- **Cloud-only placeholder:** maps to `Unverifiable` and is re-uploaded, as before.
- **Dropbox conflicted copy:** it has a different name and is never referenced, so it is
  harmless.
- **Stale cache:** an entry whose (size, mtime) changed forces a re-read.
- **No folder-level skip (OD-02):** every blob of a tree is probed, so no tree is published
  with absent blobs.
- **Fault-injection wrapper:** forwards `check_published` and `should_stop`.

### Prompt quit
- **Publish:** yields between objects with no partial state record. On resume, objects already
  uploaded are not uploaded again.
- **Apply stop placement:** only between packages and between staging folders, always before
  commit.
  - `abort_staging` cleans up, so no add-on is left half-installed without recovery.
  - A package that has started committing finishes whole.
- **Run state after a stop:**
  - `run_apply` keeps `out.stopped` as None.
  - `apply_report` covers only packages it attempted.
  - Restore `settle(None)` is a no-op, so a queued restore stays queued.
- **Settings capture:** not interrupted mid-write by the new stops.

### Tray and quit wiring
- **Stable tray menu:** the menu is built once (`TrayItems`) and item ids are kept for the life
  of the app (OD-03).
- **One quit path:** every quit route goes through `start_quit` → `begin_quit`.
  - `begin_quit` sets `abort_reads` and calls the hub's `request_quit`.
  - Keep running calls `cancel_quit`, resets `abort_reads` and clears `quit_started`.
- **Exit:** `quit_ready` is logged before `cx.quit()`.
- **One-second fallback:** `quit_watch` shows the Quit sheet with live text if nothing on
  screen explains the wait.
- **Hub log sink:** writes plain step labels and add-on names only.

### Computer and group operations
- **Variant boundary:** a cross-variant switch is refused in both the runtime (`check_join`)
  and the app.
- **Guided consent:** the consent ticks and digest flow from CheckWow (`app.rs` `cg_absorb`) to
  the runtime, which re-judges the folder and requires consent for an unfamiliar client.
- **No silent group creation:** switch and provider change never create a group. Provider
  change checks that the group id, enrollment id and product all match.
- **Nothing deleted:**
  - Switch archives `admission.json`, `pending-report.json` and `authority-*` to `left-{group}-*`.
  - History (`changes.jsonl`), audit and recovery points are kept.
  - Add-ons are not removed (checked in the existing switch test).
- **Per-group state:** removal, settings-local, restore and rollback files start fresh in the
  new group. The removal baseline is keyed by install root, so a folder change causes no
  spurious uninstalls.

### Log tab
- **Bounded reads:** the first read is the last 256 KiB. Each poll reads at most 1 MiB.
- **Bounded memory:** at most 2000 lines of at most 2000 characters each. A partial line is
  flushed when it exceeds 8000 bytes.
- **Rotation (OD-14):** shrinkage and replacement (by comparing the head bytes) are detected,
  and the new file is read from its start. Tests cover both.
- **Single source:** the tab tails the same file "Open log file" opens, which honours
  `WOWSYNC_LOG`.
- **Profile redaction:** still applies, in either slash style and any letter case.
