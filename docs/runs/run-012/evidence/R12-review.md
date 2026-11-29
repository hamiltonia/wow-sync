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

## Re-review of the review fixes (`git diff da70ec1..main`, main `7370872`)

- Re-read the fix diff:
  - `provider.rs`
  - the `service.rs` hooks
  - `effects.rs` / `exec.rs` / `explain.rs`
  - runtime `computer_group.rs` and `settings_cycle.rs`
  - app `backend.rs`, `app.rs` and `diag_log.rs`
- Ran the fix's own `review_fixes` e2e tests plus six throwaway probes in the same module, with
  `cargo test -p wow-sync-runtime --lib review_fixes -- --test-threads=1`. The single test
  thread is needed because the provider's verified cache is process-global and the tests
  clear it.
- Result: 9 passed, 3 failed. All 3 failures are throwaway probes, described below.
- The probes are reverted and not committed.
- Not run: the app crate tests and any real-machine scenario.

### Status of the original findings

| Finding | Status | Basis |
|---|---|---|
| F-1 same-size corrupt object never repaired | **partially fixed** | See F-1 residual below. A missing or aged cache entry now leads to a full hash and a repair, but only during a publish pass that probes the object. |
| F-2 master folder change broadcasts settings | **fixed** | Probe `zz_rr_f2_master_change_original_scenario` passed. |
| F-3 any UI command stops an apply | **fixed** | See "Re-checked and sound". |
| F-4 absolute paths in the Log tab | **partially fixed** | See RR-3. |
| F-5 WoW-running gate on folder change | **fixed** | See "Re-checked and sound". |
| F-6 … F-9 (notes) | unchanged | No fix was in scope. |

Detail for F-2:
- My original scenario passed: A is the master, changes folder to the OLD_BACKUP install, then
  A and B sync.
  - B kept `v = 2`.
  - A's own file was untouched while the choice was pending.
- The pending state survived `a.restart()`. It is stored in `settings-source-{group}.json`.
- A non-master folder change (`zz_rr_f2_non_master_folder_change`) creates no pending state and
  published nothing. A kept `v = 2`.

### New or residual findings

**F-1 residual (major): a publisher that has nothing new to publish never re-checks objects, so the original scenario is still not repaired**

- **Location:**
  - `crates/wow-sync-adapters/src/provider.rs:372` (trust rule).
  - Probing only happens inside the publish step (`crates/wow-sync-runtime/src/service.rs`
    ~3930-3950).
- **Probe `zz_rr_f1_restart_no_cache_no_change_repairs`:**
  1. A publishes Alpha.
  2. The blob is damaged with its size and mtime kept.
  3. A restarts with no cache file.
  4. A runs two sync passes with no add-on change.
  5. Result: the blob is still `"alpha-v2"`. B joins and does not get Alpha (`None`).
- **Why the fix's tests pass:** both add a new add-on (Beta or Gamma) to force a publish.
- **Remaining gap:**
  - In a stable group, a corrupt shared object stays until the publisher next publishes
    something. That can be never.
  - Every peer, and every newly joined computer, fails "did not verify" on each pass meanwhile.
  - Peers' did-not-verify results are not fed back to the publisher.
- **Safety:** holds. Nothing bad is applied.
- **Suggested fix (either):**
  - Run the bounded rolling re-verification on idle passes as well.
  - Re-probe objects of packages that peers report as not verifying.
- **Suggested test:** the probe above, asserting the blob is repaired within N no-change passes.

**RR-1 (minor): a future `verified_ms` in `provider-verified.txt` is trusted indefinitely**

- **Location:** `provider.rs:372`. `now_ms().saturating_sub(s.verified_ms)` is 0 when the stamp
  is in the future, so the 3-day window never opens.
- **Cause:** `load_verified` (`provider.rs:~105`) accepts any parsable value. A corrupt file, or
  a system clock that was ahead and was later corrected, produces such stamps.
- **Probe `zz_rr_f1_future_stamp_never_ages`:**
  1. The saved stamps are set to `99999999999999`.
  2. The blob is damaged with its mtime kept.
  3. A restarts, 30 days are simulated, and a publish pass runs.
  4. Result: the blob is still `"alpha-v2"`.
- **Not affected:**
  - Missing, truncated, foreign-root or garbled lines are handled safely. They are skipped, and
    those objects are hashed.
  - The read is capped at 64 MiB and at 200,000 entries.
- **Suggested fix:** treat a stamp later than now as "unknown", or clamp it to now.
- **Suggested test:** the probe above.

**RR-2 (minor): a damaged `settings-source-{group}.json` silently ends the F-2 hold (fails open)**

- **Location:** `crates/wow-sync-runtime/src/settings_cycle.rs:967` (`load_source` maps read and
  parse errors to `None`) and `:1105`.
- **Probe `zz_rr_f2_corrupt_source_file`:**
  1. After a master folder change, the file is overwritten with invalid JSON.
  2. `settings_source_pending()` returns `None`.
  3. The next A then B passes publish the moved folder's settings.
  4. Result: B's file became `AlphaDB = { OLD_BACKUP = true }`.
- **Likelihood:** low, because the file is written atomically. When it does happen, the result
  is the very group-wide overwrite F-2 prevents.
- **Suggested fix:** an unreadable or unparsable source file keeps the hold. Treat it as pending
  and show the choice.
- **Suggested test:** the probe above, asserting the hold stays.

**RR-3 (minor): Log tab redaction gaps (F-4 residual)**

- **Location:** `crates/wow-sync-app/src/diag_log.rs:74` (`hide_other_paths`) and app
  `backend.rs:453` (`adopt`).
- **Paths with spaces are only partly hidden.** The `<path>` scan stops at whitespace
  (`diag_log.rs:87`):
  - `C:\Program Files (x86)\World of Warcraft\_retail_` becomes
    `<path> Files (x86)\World of Warcraft\_retail_`.
  - The fix's own test uses `X:\Other Place\_retail_` and only asserts that `X:` is gone.
- **A newly chosen folder is not labelled until restart.** `hide_root` runs only when the
  service is opened (`backend.rs:1061-1062`), not in `adopt` after a WoW or Dropbox folder
  change. The new location falls back to the whitespace-truncated `<path>` rule above.
- **Some network shares are not detected.** A UNC path is caught only at the start of the
  message or after whitespace, so `"\\nas\share"` in quotes or parentheses is not hidden.
- **Account and character names may still appear (by inspection, not reproduced).**
  - Root labelling keeps the relative tail of a path.
  - An `FsError` (Display `"{kind} at {path}: …"`) on a saved-settings file would read
    `<wow>\_retail_\WTF\Account\NAME\Realm\Char\SavedVariables\…`.
  - It reaches the log through lines such as `sync cycle failed: {e}`.
- **Suggested fixes:**
  - Call `hide_root` in `adopt`.
  - End `<path>` at a path-segment boundary instead of at whitespace, or hide to the end of the
    path-like run.
  - Replace the segments after `WTF\Account\` with placeholders.
- **Suggested test:**
  - `format_line` of `C:\Program Files (x86)\World of Warcraft\_retail_\WTF\Account\ACC\x.lua is locked`
    contains neither `World of Warcraft` nor `ACC`.
  - A folder chosen after start shows as `<wow>`.

**RR-4 (note): the verified-cache save rewrites the whole file**

- **Location:** `provider.rs:131` (`save_verified`), called after every publish step
  (`service.rs:3950`).
- **Cost:** when anything was hashed (a dirty cache), it rewrites the whole file. At the
  200,000-entry bound that is tens of MB per pass.
- **Durability:** the file is not fsynced. Loss is safe: those objects are hashed again.
- **Eviction:** it uses `retain(verified_ms > cut)` (`provider.rs:67`). Many identical stamps
  can drop far more than a tenth, but that is no worse than the old clear-all.

**RR-5 (note): the trust window is by design and leaves repair delayed**

- **Behaviour:** within the 3-day window, or while the 256 MiB per hour budget is spent, a
  same-size corruption under a recent hash is not repaired.
- **Evidence:** probe `zz_rr_f1_normal_restart_trust_window` (normal restart with the cache file
  kept). The blob stayed `"alpha-v2"`.
- **Status:** this matches OD-15. It is recorded so the delay is not mistaken for a defect.

**RR-6 (note): explicit settings commands still run while the F-2 choice is pending**

- **Location:** `service.rs:1457` (`RestoreSettings`), plus `ChooseSettings` and
  `RestoreRemovedSettings`.
- **Behaviour:** these still write group revisions while the choice is pending. Only the
  `ShareSettings*` commands are refused.
- **Assessment:** they are explicit owner choices of known checkpoints, not unasked publication
  of the new folder. Acceptable, but the pending banner could say that sharing is held.

### Re-checked and sound

**F-1 cache file:**
- It lives in the local state folder, never in the shared provider folder.
- The header is bound to the provider root. A foreign or missing header, missing fields and
  unparsable numbers all add nothing, so those objects are hashed.
- An entry is trusted only if both the size and the mtime match. Any change triggers a full
  hash, and a mismatch is re-uploaded.
- Writes go to a temp file and are renamed into place. A failed write leaves the cache dirty for
  retry.

**F-2 hold and choice:**
- The pending record is written before `enrollment.json`, so a failure in between only holds
  settings back.
- While pending, `settings_cycle` returns before capture, publish or apply. Peer pushes to this
  computer wait too.
- `ShareSettings*` commands are refused while pending.
- `PushThisFolder` publishes only units for which this computer is still the authority. It is
  cleared after that pass.
- `KeepGroupSettings` resets the authority epoch, so the activation capture never publishes. It
  requests the shared copy, keeping a recovery copy.
- The fix's tests confirm recovery retention.

**F-3 apply interruption:**
- `should_stop` reads only `cancel`, which is `abort_reads`.
- `abort_reads` is set only by quit and reset by "Keep running" (`app.rs:1050`).
- Lookups (`Refresh`, `CheckWow`, `CheckProvider`) no longer arm `command_pending`.
- Remaining commands that interrupt (Pause, group actions) only yield reads and uploads, which is
  correct.
- Packages left over after a quit are reported as `Skipped(Postponed)` with honest text. The
  report kind is `Skipped`, as before.

**F-5 WoW-running gate:**
- `change_wow_folder` observes the target `install_root/variant` before any write.
- The fix's test `a_folder_change_is_refused_while_the_game_runs_from_the_new_folder` passed.

### Re-review counts

New or residual findings only. The original F-6 to F-9 notes are unchanged.

| Severity | Count |
|---|---|
| critical | 0 |
| major | 1 (F-1 residual) |
| minor | 3 (RR-1, RR-2, RR-3) |
| note | 3 (RR-4, RR-5, RR-6) |

## Final check (`git diff 6975915..main`, main `2eb309c`)

**What I ran:**
- I re-read the diff for `provider.rs`, the `service.rs` repair step, `settings_cycle.rs`
  `load_source`, and app `diag_log.rs` and `backend.rs` `adopt`.
- **e2e:** `cargo test -p wow-sync-runtime --lib review_fixes`.
  - I added one throwaway probe: my original F-1 scenario.
  - Once single-threaded: **11 passed, 0 failed**.
  - Three more times in parallel: **11 passed** each time.
- **Log redaction:** one throwaway probe in the app crate, `cargo test -p wow-sync-app zz_final`.
- I reverted both probes and committed neither.
- I did not run the full workspace suite or any real-machine scenario.

### Status

| Item | Status | Basis |
|---|---|---|
| F-1 rest (no new add-on) | **fixed** | My original scenario, with no restart, no forget and no new add-on, now converges: B reports Failed, and A's next pass distrusts and re-uploads the object (`service.rs:4190` `repair_step`). The probe printed `FINAL-F1 round 0: blob="alpha-v1" b=Some("alpha-v1")`. The timer sweep (every 10 min) covers aged or unknown entries without a publish. |
| RR-1 future stamp | **fixed** | `load_verified` drops stamps more than 60 s in the future, and `probe_object` refuses them as well. Covered by `a_future_stamp_in_the_remembered_checks_is_not_believed`, which passed. |
| RR-2 corrupt source file | **fixed** | `load_source` now treats both an unreadable file and an unparsable one as pending (fails closed). Covered by `an_unreadable_settings_source_file_keeps_the_hold`, which passed. Resolve still works because `push_once` is `None`. |
| RR-3 Log redaction | **partially fixed** | Fixed: quoted, bracketed and space-containing absolute paths; UNC after punctuation; roots added in `adopt`; `WTF\Account` names. A residual remains; see FC-1. |

### Findings

**FC-1 (minor): a realm folder with a space still leaks the rest of the realm name and the character name**

- **Location:** `crates/wow-sync-app/src/diag_log.rs` `hide_wtf_names`. `ends_segment` treats
  whitespace as the end of a segment.
- **Probe output:** `<wow>\_retail_\WTF\Account\MYACC\Argent Dawn\Thrall\SavedVariables\Foo.lua`
  is logged as `…\WTF\Account\<account>\<realm> Dawn\Thrall\SavedVariables\Foo.lua`.
- **Why it matters:**
  - Realm names with spaces are common (Argent Dawn, Twisting Nether).
  - After `<wow>` labelling the path is no longer absolute, so `hide_other_paths` does not
    swallow the rest.
- **Lesser case in the same function:** `D:\Games, old\WoW\x.lua` is logged as
  `<path>, old\WoW\x.lua`, because `, ` ends a path. This is rare.
- **Suggested fix:** inside `WTF\Account\`, end a segment only at a separator. For example, use
  `<character>` up to the next `\` or `/`, or up to `SavedVariables`.
- **Suggested test:** the probe line above contains none of `Dawn` or `Thrall`.

**FC-2 (note): test isolation of the process-global verified cache**

- **Shared state:** `VERIFIED`, `VERIFIED_DIRTY`, `REVERIFY_WINDOW` and `OBJECTS_REREAD` are
  process-global. The e2e tests share them, and three of them call
  `forget_verified_for_tests()`.
- **Flakiness risk to CI is low.**
  - A concurrent `forget` only removes trust, which causes more hashing and more repair.
  - No e2e test asserts that a damaged object stays trusted. The trust assertions are in the
    adapters unit test, and only that test calls `forget` in its own binary.
  - A concurrent `save_verified` can clear the dirty flag before another test's root is written
    (the global `VERIFIED_DIRTY` swap). That too only causes extra hashing after a restart.
  - Four runs (one serial, three parallel) were all green.
- **Masking risk is real but nondeterministic.**
  - Examples: `a_peer_that_cannot_verify_an_object_gets_it_repaired_by_the_publisher` and
    `a_future_stamp_…` could pass even if their specific mechanism (the suspect path, the
    future-stamp check) regressed.
  - That happens only if a parallel test's `forget` lands between the publisher's passes.
- **Suggested fixes (either):**
  - Have the `forget` and `age` test helpers act on one root only, as `age_verified_for_tests`
    already does.
  - Mark the cache-dependent tests serial.
- **Production holds no stale state across roots or groups.**
  - Keys are `(provider root, rel)`, and `rel = groups/{g}/blobs/…`, so roots and groups never
    alias.
  - An entry is trusted only while the size and mtime of that exact file are unchanged.
  - After a provider-folder change, the new root has no entries until a restart, because
    `verified_loaded` stays true (`service.rs:3945`). Its objects are hashed, which is safe.
  - The file is then rewritten with the new root header, and the old root's lines are dropped
    from disk, which is harmless.
  - A group switch keeps old-group entries in memory. They are keyed by the old group id and
    are never consulted.

**FC-3 (note): the first repair sweep with no cache file hashes every group object at once**

- **Location:** `service.rs:4248`. `last_sweep_ms` starts at 0, so the first pass after start
  sweeps.
- **Cause:** `reverify_exhausted` counts only re-checks of aged entries. Unknown entries are
  hashed in full without a budget.
- **When it happens:** on the first start after upgrading from v0.4.0, or after the cache file
  is lost, or after moving the provider folder.
- **Effect:**
  - It is a one-off full read of the group's objects. It yields to quit (`Yielded` returns).
  - It is safe, but slower than OD-15's "about 3 s" first-publish expectation, which assumes
    the file is present.

**FC-4 (note): any Failed report from a peer causes a full re-hash of that package**

- **Location:** `service.rs:4223`. Every `ReportKind::Failed` result, from any peer state with a
  new seq, triggers `distrust_object` and a full hash of that package's objects. This path has
  no budget.
- **Effect:**
  - A peer with a persistent unrelated failure (disk full, access denied) makes the publisher
    re-hash the package each time that peer publishes a new state.
  - The cost is bounded by package size, and each `(computer, seq)` is handled once.
  - It is wasted work, not unsafe.
- **Suggested refinement:** act only on a verification-failure reason, if the report carries
  one.

### Re-checked and sound

- **Gates:** `repair_step` uses the same gates as `publish_step`: no journals left and standing
  Active. It also uses the same publishable set (`inventory_without(withheld)`), so it cannot
  upload anything a publish would not.
- **Yielding:** `repair_step` yields to quit, and its cursor resumes the sweep.
- **`save_verified`:** it now also writes when the file is missing.
- **Future-stamp slack:** 60 s.
- **Fail-closed source record:** a pending record with an empty folder is still resolvable by
  both choices.
- **`hide_root` in `adopt`:** a folder chosen after start is labelled at once, and the old
  location stays hidden.
- **Root matching:** it ignores letter case and slash style, and requires a path boundary, so
  `WoW2` is not matched as `WoW`.
- **Unbounded `<path>`:** it now hides to the end of the line, which over-redacts rather than
  leaks.

### Final-check counts (new findings only)

| Severity | Count |
|---|---|
| critical | 0 |
| major | 0 |
| minor | 1 (FC-1) |
| note | 3 (FC-2, FC-3, FC-4) |
