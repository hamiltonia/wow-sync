# R12-runtime evidence

Interface commit: **a6e11d1** (merged to main as 1bac2e5). Interface changes: none.

## Baseline (main e176d75, owner-size lab)

Lab: `D:\WoWSyncLab\R12-runtime\` — read-only robocopy of the dev AddOns (36,151 files, 3.51 GB, 113 folders),
driver `crates/wow-sync-runtime/examples/publish_lab.rs`, release build, Windows with Defender real-time scanning.
"Reread" = provider objects fully read and hashed by `ProviderRoot::check_object` during the pass.

| Pass | Baseline | After |
|---|---|---|
| A first publish (35,743 objects) | 97.9 s (reread 0) | 72.1 s (reread 0); upload-bound, noisy (Defender) |
| A no change | 0.38 s | 0.37 s |
| One small add-on changed (2 new objects) | **9.6 s**, reread 35,741 objects / 3,579 MiB | **2.9 s**, reread 0 |
| 40 add-ons changed (143 new objects) | **8.9 s**, reread 35,600 / 3,576 MiB | **3.4 s**, reread 0 |
| A no change again | 0.38 s | 0.36 s |
| B first apply (3.5 GB, apply-time hash verified) | 491 s | not re-run on the fixed build (apply unchanged) |
| B next pass | 0.74 s | not re-run |

Cause: every publish re-read and hashed every already-present provider object (M-05, retry 2).
A first run of the fixed build still reread everything (`after1-bug.out`) because the `Faulty` effects wrapper
did not forward the new `check_published`; fixed in the same run.

## Done

- Fast publishing: `PublishEffects::check_published` (core default keeps M-05), `ObjectRef.size`,
  `ProviderRoot::probe_object` + bounded in-process verified cache; the real publisher reads no bytes of existing objects.
  Wrong length: replaced. Written/hashed by this process and then changed (length or mtime): re-hashed once.
  Apply still hash-verifies every blob. Docs: `publication.md` §4, `tests.md`.
- Progress: publishing events now carry the add-on name, bytes done/total, objects done/total (`PublishProgress::step_for`).
- Empty-name log line: the 25+ aggregate record is now named "36 add-ons: A, B, C, D, E and 31 more" (`changes::names_text`).
- Tests: `provider::tests::probe_trusts_length_but_rereads_after_a_change_and_never_hashes_otherwise`,
  `tracking::tests::publishing_progress_names_the_addon_and_counts_bytes`,
  `changes::tests::many_names_read_as_a_count_and_a_few_names`; section `R12-runtime` in `tests/required-cases.toml`.

## Decisions made

- D-34 Q12-1 relaxes M-05 only in the real publisher; the core default and its test are unchanged.
- Cache policy: no history, trust length; written/hashed here and unchanged, verified; changed, re-hash.
  In-process only (200,000 entries, cleared when full); a restart trusts length again.
- Folder-level skip of unchanged folders was not added; the stat-only probe already brings a small change to ~3 s.

## Part 2 (prompt quit, group operations, logs, memory)

- Prompt quit: `ApplyEffects::should_stop` (core, default false); real effects answer from the quit flag (`read_ctl`).
  Apply stops between packages and between folders while staging (the first package/folder in progress finishes whole).
  Publish already yields between objects: no state record is written, and the next start re-probes and uploads only the rest.
  Not interruptible by design: recovery, settings operations, and a single huge file copy (limit: one file).
- Hub (`history.rs`): `QuitWait` (step, add-on, progress), log sink lines "quit requested", "waiting for <step>",
  "ready to quit after N ms", start/finish lines and progress lines about every 10 s (not a flood).
  The runtime does not attach a sink itself (it would flood History); the app calls `progress_hub().set_log_sink`, `request_quit`, `cancel_quit`, `quit_ready`, `quit_wait`.
- Computer/group operations (`computer_group.rs`): `computer_info`, `list_groups` (read-only), `check_/change_wow_folder`,
  `check_/change_provider_folder`, `switch_group`. Variant boundary: different product/folder is refused; same variant needs guided
  confirmation if unfamiliar. Provider change only to the same group + same enrollment id; never creates a group.
  Switch validates the target and consent first, then self-retires, archives group-scoped local files, and enrolls (guided).
- Tests (all in `tests/required-cases.toml` section `R12-runtime`): `e2e::tests::computer_group_ops::*` (5), `e2e::tests::prompt_quit::quit_during_a_publish_leaves_no_state_record_and_the_next_start_resumes`,
  `effects::tests::an_apply_stops_before_the_next_package_when_quit_is_requested_and_resumes_after`,
  `effects::tests::the_fault_wrapper_forwards_the_publish_check_and_the_stop_request` (fails if the wrapper swallows the check/stop),
  `history::tests::{a_pending_quit_logs_what_it_waits_for_and_how_long_it_waited, long_steps_log_a_start_a_finish_and_progress_lines_between, progress_lines_are_not_a_flood}`.

## After (final build, owner-size lab, Defender active)

| Step | Baseline | After |
|---|---|---|
| A first publish (35,743 objects) | 97.9 s | 73.3 s |
| A no change | ~9 s | 0.36 s |
| A one small add-on changed | 9.6 s | 2.9 s |
| A 40 add-ons changed | 8.9 s | 3.4 s |
| B first apply | 491 s | 461 s (hash-verifies every blob; Defender-bound) |
| B next pass | - | 0.38 s |

Memory: sampled `PrivateMemorySize64` of the `publish_lab` process every 2 s over the whole run (A publish passes and B's apply):
maximum 71.5 MiB (limit 100 MiB). Method: `Start-Process publish_lab.exe` and poll its PID; only that PID.

## Decisions made (part 2)

- Unfamiliar client at a new folder always needs guided confirmation; a different variant is refused (SPEC boundary, via `check_join`).
- Archive (not delete) group-scoped local files when leaving a group; if enroll fails after retirement the computer stays retired/unenrolled and setup can resume (pre-validation makes this unlikely).
- Apply stop granularity: package/folder; the first unit started always completes (keeps "a write in progress finishes whole").
- Quit log sink is wired by the app, not by the runtime.

## Open issues

- App must wire the hub sink/quit calls (see Part 2); it may duplicate its pump's phase lines.
- `history_ui::what_text` returns "" for New to New aggregate records (app change).
- A single very large file copy cannot be interrupted mid-file.
- `list_groups` counts member records not marked retired; a computer that left may still be counted until its record is updated.
- B's first apply is bound by per-blob hash verification (kept on purpose) and Defender scanning.
## Review fixes (F-1, F-2, F-3, F-5)

F-2 interface commit: 508fd69.

### F-1: same-size corrupt shared object

- `probe_object` no longer trusts an object by length. It is trusted only when the machine's remembered check has the same size and mtime and is under 3 days old; anything else is hashed in full and a mismatch is replaced.
- The remembered checks are persisted in the state folder (`provider-verified.txt`, loaded when the service first publishes, saved after each publish step); bounded at 200,000 entries (oldest tenth dropped); the aged re-check is budgeted to 256 MiB per hour.
- Tests: `e2e::tests::review_fixes::a_same_size_corrupt_object_is_repaired_by_the_next_publish_and_the_peer_converges` (same size, mtime preserved, cache lost, restart), `...a_remembered_object_that_was_not_checked_for_days_is_hashed_again`, and the adapter tests in `provider::tests`.
- Limit: a copy damaged keeping size and mtime right after a check stays unseen until the 3-day re-check; the peer still refuses it at apply (hash check), so nothing corrupt is installed.

Measured on the owner-size lab (35,741 objects, 3.5 GiB, hot disk cache):

| Step | Time | Provider objects reread |
|---|---|---|
| First publish after a restart, with the persisted file | 2.9 s | 0 |
| Same, no change | 0.6 s | 0 |
| First publish after a restart, file missing (upgrade, lost state) | 11.5 s | 35,741 (3,579 MiB) |
| First publish of a new group (re-run) | 69.4 s | 0 |
| No change / one add-on / 40 add-ons | 0.37 s / 3.0 s / 3.3 s | 0 |
| B first apply | 458 s | - |

Memory in the re-run: sampled private memory, peak 71.9 MiB.

### F-2: settings source after a folder change

- Interface changes:
  - New exported `SettingsSourceChoice {KeepGroupSettings, PushThisFolder}` and `SettingsSourcePending {since_unix_ms, folder}`.
  - New `SliceService::settings_source_pending() -> Option<SettingsSourcePending>` and `resolve_settings_source(choice) -> Result<String, ServiceError>`.
  - While a choice is pending, no settings are captured, published or applied, and `ShareSettingsWhenReady`, `ShareSettingsNow` and `ShareSettings` fail with "choose where this computer's settings come from first".
  - `change_wow_folder` records the pending state only when this computer holds settings authority with settings consent on. State file: `settings-source-<group>.json`.
- `KeepGroupSettings` (recommended default): the group's settings are applied here; the local ones are kept as recovery copies. `PushThisFolder` publishes this folder's settings as the next automatic revision.
- Tests: `review_fixes::{after_a_folder_change_the_master_publishes_no_settings_until_a_choice_is_made, keeping_the_groups_settings_applies_them_here_and_keeps_the_local_copy, pushing_this_folder_is_an_explicit_choice_that_reaches_the_group}`.

### F-3: only Quit stops an apply

- `RealEffects::should_stop` follows the quit flag only; a waiting UI command no longer aborts an apply between add-ons.
- New `Explanation::Postponed {package}` ("will be updated on the next sync; the app was closing") replaces "not available yet" for add-ons left after a quit.
- Test: `effects::tests::a_waiting_ui_command_never_stops_an_apply_between_add_ons_and_a_quit_reports_the_rest`.

### F-5: WoW running at the new folder

- `change_wow_folder` refuses when the game runs from the new folder. Test: `review_fixes::a_folder_change_is_refused_while_the_game_runs_from_the_new_folder`.

### Decisions made (review round)

- `PushThisFolder` goes through the normal automatic publish path, as a revision, not a `build_push` record.
- The 3-day / 256 MiB-per-hour re-check values are my choice; they bound the cost while limiting how long an invisible same-mtime corruption survives.
## Re-review fixes (F-1 rest, RR-1, RR-2)

- F-1 rest (a): `SliceService::repair_step` runs before every publish step. Every 10 minutes it walks the publisher's own objects (saved position, stops when the hour's re-check budget is spent) through the normal check, so aged or unknown objects are hashed and a bad one is re-uploaded, also when there is nothing to publish.
- F-1 rest (b): the peer's existing apply report is the signal (no record format change). A peer whose apply hit a hash mismatch reports `Failed` for the package. The publisher distrusts and re-hashes that package's objects once per reported state and re-uploads a bad one, ahead of the sweep. A `Failed` report for another reason costs one package re-hash. The pass note reads "repaired N shared files".
- RR-1: a remembered stamp later than now (+60 s) is dropped on load and not trusted at probe time.
- RR-2: a settings-source file that exists but cannot be read or parsed counts as a pending choice (hold kept, choice shown again; resolving it works). The file was already written atomically. A file that is simply missing still means "no choice pending" (nothing marks it as expected); noted as a limit.
- Tests (all in `review_fixes`): `a_damaged_object_is_repaired_with_nothing_new_to_publish_and_the_peer_converges`, `a_peer_that_cannot_verify_an_object_gets_it_repaired_by_the_publisher`, `a_future_stamp_in_the_remembered_checks_is_not_believed`, `an_unreadable_settings_source_file_keeps_the_hold`.
- Interface changes: none to existing types. New `wow_sync_adapters::provider::{distrust_object, reverify_exhausted}` and `wow_sync_core::plan::publish_objects_where`. The app can show `SyncReport.publish_note` "repaired N shared files" as a "repairing shared files" status; there is no separate status field.
## Check round 1 fixes (G2, G3, timing)

- **G2:** after a folder change and "Keep the group's settings" the master's epoch stayed `epoch_clean:false`, so no later session was ever shared. When the authority's live file equals the shared state (`Case::InSync`) the epoch is now clean, which returns the master to normal sharing; `PushThisFolder` was unaffected. Tests (`review_fixes`): `after_keeping_the_groups_settings_the_masters_next_session_is_shared` (exact check sequence: baseline, folder change, Keep, a session edits a file, the peer receives it), `a_non_master_that_moved_folders_is_not_asked_and_shares_nothing`; the existing `after_a_folder_change_the_master_publishes_no_settings_until_a_choice_is_made` still proves the pause holds until a choice.
- **G3, chosen: planned totals known up front.** `ProgressEvent.items_total` / `bytes_total` for `Phase::Publishing` are fixed for the pass: the de-duplicated objects (files plus tree records) and file bytes the pass checks, set before the first object (`plan::publish_totals`). Fields `items_done`/`bytes_done` count objects/bytes checked or uploaded; they never exceed the totals. Cause of the growth: the F-1 re-check ran before the total was set and counted into the same events; it is now not counted, and tree records no longer add to `bytes_done`. "Still to upload" cannot be known cheaply (it needs the provider check), so the headline should read "checked/published X of Y". No new fields. Test: `review_fixes::publish_progress_totals_are_the_planned_totals_and_never_grow` (fails without the fix).
- **Side fix found by the timing run:** on a computer's first publication the F-1 sweep uploaded every missing object ("repaired 35743 shared files", no progress shown). The re-check now leaves missing objects alone before the first publication; the publication uploads them with progress.
- **Timing (3 matched, alternating trials on `D:\WoWSyncLab\R12-runtime`, 35,743 objects, 3.5 GiB, release builds, `examples/bench_lab.rs` built in both trees):**

| Whole pass | v0.4.0 trials (s) | v0.4.1+ main trials (s) | Median v0.4.0 | Median now |
|---|---|---|---|---|
| A first publish | 88.0, 88.5, 85.3 | 87.7, 89.0, 81.7 | 88.0 | 87.7 |
| A no change | 0.37, 0.38, 0.39 | 0.37, 0.37, 0.37 | 0.38 | 0.37 |
| B first apply | 490.9, 456.9, 400.7 | 408.0, 466.1, 464.1 | 456.9 | 464.1 |

  Run-to-run spread on the apply (400-491 s) is larger than any difference: **noise (Defender/disk), no regression**. The checker's single 91.7 vs 106.7 s and 380.7 vs 439.0 s fall inside this spread. Apply code is unchanged by F-1 (the peer report only reads the existing apply report). Raw: `D:\WoWSyncLab\R12-runtime\bench.out` (before the sweep fix: `bench-prefix.out`).
- Interface changes: none to types. New `plan::publish_totals`, `ProgressHub::set_min_interval` (tests).
## G4 - Keep leaves a clean master in the same operation

Cause: after Keep the epoch was evaluated unclean at re-activation (live = the moved folder's old settings) and only a later idle InSync evaluation (G2) marked it clean. If play started before that pass, the session end was never shared.

Fix: the settings cycle records an adoption for each Keep-driven Yield on an authority unit. After the group copy is applied and verified in the same pass, `finish_adoptions` (settings_cycle.rs) sets the capture/last_applied/basis to the adopted checkpoint, keeps authority, marks the epoch clean, and persists both records before the pass returns. No interface change.

Orderings:
- Keep chosen while WoW runs: settings passes do not run, nothing from the moved folder is published, the request stays queued. When the game closes the group copy is applied (edits kept as a recovery copy), the adoption finishes clean, later sessions share.
- Keep, then WoW starts immediately: the apply pass already persisted clean, so the session end is a normal changed session from the adopted baseline.
- Crash between apply and persist: nothing is recorded as clean; the next idle pass sees live = group copy and the G2 `InSync` path marks it clean. An edit made before that stays held (fail safe).

Tests (e2e review_fixes): `a_session_that_starts_right_after_keep_is_shared_with_no_idle_pass_in_between` and `keep_chosen_while_the_game_runs_applies_later_and_then_shares_normally`. Both fail with the service.rs hook removed (verified), pass now. Both verify tiers pass.
