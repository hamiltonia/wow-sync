# R13-fix1 evidence

Branch `run013/R13-fix1` (from main 5f33048). Verify: `cargo xtask verify --tier offline` PASS
(fmt, clippy, test, required-cases, deny, markdown-links) and `--tier native` PASS. No
assertions removed, no cases skipped.

## Items

| # | Item | Status | Tests |
|---|------|--------|-------|
| 1 | Variant identity / unfamiliar-client (R-02, A-46) | done | `R-02:snap`, `A-46:snap` (ported to `wow-sync-snap/src/variant.rs`) |
| 2 | Panic recovery, unreadable config, quit label | done (see open issues) | service `a_panic_in_a_command_is_reported_and_the_service_keeps_working`, `looking_things_up_never_waits_for_or_interrupts_a_running_pass`; backend `a_command_that_panics_reports_an_error_and_frees_the_buttons`; snap `snap_an_unreadable_enrollment_starts_unenrolled_and_offers_setup_again`; model `ending_the_program_is_always_named_quit` |
| 3 | File counts and bytes in progress | done | engine progress test in `snap_safety`; model `saving_progress_reads_files_and_bytes` |
| 4 | This computer's own last save/apply time | done | model `this_computer_shows_its_own_state_and_last_save_or_apply`; snap `snap_this_computers_row_carries_its_last_save_or_apply_time` |
| 5 | Second first-start duplicate group | done | `snap_second_first_start_refuses_an_existing_group_name_and_joining_it_makes_one_group` |
| 6 | Restore offered only where valid | done | `restore_is_hidden_on_the_current_entry_and_on_add_ons`, `a_snapshot_of_one_file_says_1_file` |
| 7 | ARCHITECTURE / REPO-MAP for snapshot model | done | markdown-links gate |
| 8 | Measurements on owner-size data | done | `examples/snap_lab.rs` |

Required cases added in `tests/required-cases.toml` section R13-fix1 (two cases, 12 tests).
`tests/RETIRED-CASES.md` updated: `A-46:core`/`R-02:core` no longer retired; re-pointed and
kept-behaviour tables added.

## Decisions (alternatives)

- Item 5: an existing "New" group name is refused at first setup, with a message to join or
  rename. Alternatives: auto-join (could join an unrelated group of the same name) and
  numbering (the original bug). The dev path retries by joining. Switching group keeps numbering.
- Item 2: `catch_unwind` around tick and commands, then reload from disk; a poisoned lock is
  tolerated. Alternative: abort and restart process (loses the GUI session). A corrupt
  config is treated as unenrolled; the log line carries no paths.
- Item 4: store `last_sync_unix_ms` in the variant state (set on manifest save and apply)
  rather than infer it from the file time.
- Progress throttle 250 ms; the activity is set by the engine.

## Measurements (release, copy of the owner's add-ons: 3.75 GB, 35,852 files, 112 folders)

| Step | Time | Peak private | Progress events |
|------|------|--------------|-----------------|
| First Save | 502.3 s | 17 MiB | 1914 |
| Settings publish | 0.09 s | 14 MiB | 0 |
| B full apply | 46.7 s | 16 MiB | 144 |
| Second Save (files cached) | 15.8 s | 18 MiB | 60 |
| B second apply | 35.9 s | 16 MiB | 116 |
| Quiet checks | 0.01–0.11 s (forced 0.07–0.49 s) | ≤15 MiB | 0 |

Archive 3.23 GB. Peak memory is well under the 100 MiB gate. The lab has no GUI, so the
on-screen text was not observed; only the events were.

## Open issues

- First Save is compression-bound (about 8 min for 3.7 GB); progress is shown throughout, but
  speed is not improved.
- The retired R8-fix setup-inspection tests (quit during inspection, cancelled or replaced
  inspection) were not deeply re-reviewed against the snapshot setup.
- ARCHITECTURE's claim about where account/character boundaries are enforced should be
  double-checked by the reviewer.
- A corrupt config is overwritten if the user re-enrolls.
- Pre-existing warnings in `wow-sync-adapters/src/update_http.rs` are untouched.
