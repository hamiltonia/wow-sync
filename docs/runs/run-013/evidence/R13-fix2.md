# R13-fix2 evidence

Worker: R13-fix2, branch `run013/R13-fix2` (from main f7463c0). Source: `R13-review.md` F1–F14.
Verify (worktree): `cargo xtask verify --tier offline` PASS (fmt, clippy, test, required-cases, deny,
markdown-links); `--tier native` PASS. No assertion removed, no case skipped. All tests are synthetic.
No app was launched and no lab was used; all evidence is engine/unit tests (`cargo test`). Required cases
`R13-fix2:*` are in `tests/required-cases.toml`.

## Per-finding status

| # | Finding | Status | Tests (`snap_review.rs` unless noted) |
|---|---|---|---|
| F1 | Stale settings conflict blocked save/restore | Fixed | `r13fix2_f1_a_conflict_overtaken_by_a_new_save_is_cleared_and_nothing_is_blocked`, `r13fix2_f1_a_pending_conflict_still_asks_and_blocks_save_and_restore` |
| F2 | Missing/emptied settings shared as empty | Fixed | `r13fix2_f2_a_missing_settings_folder_is_not_shared_and_says_so`, `..._losing_most_settings_files_is_not_shared`, `..._save_with_a_lost_settings_folder_keeps_the_group_settings`, `..._empty_group_settings_are_not_applied_over_local_settings`; headline: `model::tests::each_headline_state_reads_from_the_status_alone` |
| F3 | Non-atomic two-folder swap | Fixed | `r13fix2_f3_a_crash_at_any_step_of_an_apply_leaves_folders_whole`, `..._of_an_undo_...`, `..._a_missing_live_folder_after_a_crash_is_restored_not_shared_as_empty` |
| F4 | Settings linked to add-ons the computer lacks (after undo) | Fixed | `r13fix2_f4_settings_after_undo_stay_linked_to_the_addons_this_computer_has`, `..._settings_are_not_shared_while_the_addons_here_are_unsaved_after_undo` |
| F5 | Missing acceptance coverage | A-14, A-36, A-19 (failure case) and A-03 now have tests; A-22 by the F3 crash loops; A-17 and A-25 stay with R13-check | `r13fix2_a14_unpublished_settings_are_published_linked_to_the_old_addons_before_a_save_applies` (failed before the fix: the settings were published linked to the new add-ons; the fix is in `eval.rs` `decide`), `r13fix2_a14_unsaved_addons_are_asked_about_and_the_replaced_copy_is_in_the_local_backup`, `r13fix2_a36_data_from_a_newer_format_is_not_overwritten_and_guidance_is_shown`, `r13fix2_a19_restore_applies_the_linked_addons_then_the_settings_and_a_failure_changes_nothing`, `r13fix2_a03_account_folders_mirror_as_is_including_case_and_unicode_names` |
| F6 | Keep mine/theirs with new add-ons | Fixed | `r13fix2_f6_keep_theirs_brings_the_matching_addons_with_the_settings`, `..._keep_mine_after_a_new_save_applies_the_addons_before_linking_settings` |
| F7 | Description naming an archive outside the folder | Fixed | `r13fix2_f7_a_description_that_names_an_archive_outside_the_folder_is_not_trusted` |
| F8 | Stale unfinished uploads never cleaned | Fixed | `r13fix2_f8_unfinished_uploads_are_cleaned_up` |
| F9 | Prune races arriving references; vanished data unreported | Fixed | `r13fix2_f9_a_young_snapshot_is_not_pruned_and_an_old_missing_one_is_reported`, `r13fix2_f9_a_description_whose_data_was_removed_is_reported` |
| F10 | v0.4 removal confirmation too vague | Fixed (text lists folder, groups, sizes; warns v0.4.1 computers stop; irreversible) | `r13fix2_f10_the_v04_summary_names_each_group_and_its_size` (summary data); the dialog text itself is GUI, not unit-tested → R13-check |
| F11 | v0.4 migration merges same-named groups / invisible peer | Fixed | `r13fix2_f11_two_v04_groups_with_one_name_keep_separate_folders_and_the_computer_is_listed` |
| F12 | `.wowsync` left behind on leaving a group | Fixed; SPEC.md and v0.5.0 notes updated; Settings shows size | `r13fix2_f12_switching_group_removes_the_local_backup_folder`, `..._an_unfinished_swap_keeps_the_local_backup_folder_when_leaving`; the size line is GUI → R13-check |
| F13 | Archive could change between hash and extract | Fixed | `archive::tests::r13fix2_f13_extract_fails_when_the_bytes_read_are_not_the_bytes_hashed` |
| F14 | Reserved Windows names incomplete | Fixed | `archive::tests::r13fix2_f14_reserved_device_names_include_dollar_and_superscript_forms`, `r13fix2_f14_a_folder_name_with_odd_characters_is_a_safe_group_folder` |

## Decisions (alternatives)

- **F1:** a conflict whose copy is no longer the current settings, or is gone, is cleared and the copy marked
  resolved (stays in history). Alternative: keep the state and refuse; rejected, no way out.
- **F2:** "lost" = base exists with >0 files and live folder missing, empty, or under half of a base with ≥10
  files. A heuristic; a deliberate large deletion is shown as a problem until saved explicitly by the user
  through the normal add-ons save path with a changed base. Alternative: fixed counts; rejected.
- **F3:** a swap journal (`snap-<folder>-swap.json`) is written first. Recovery rolls back unless the swap was
  already recorded (then it finishes). Alternative roll-forward always; rejected, the staged data may be gone.
  The test hook raises `Io("injected crash")` plus a flag rather than a new `SnapError` variant (avoids
  touching every exhaustive match); a "crashed" engine does not recover itself.
- **F9:** a snapshot whose description was touched within 1 h is not pruned. Cost: the oldest snapshots can
  linger up to an hour. Alternatives: reference counting or tombstones (bigger on-disk format change).
- **F13:** kept the pre-extract hash pass and also hash while extracting, so the bytes extracted are the
  bytes verified. Cost: one extra pass of hashing over the same read.
- **F11:** a name clash gets the later group's id prefix appended; v0.4 data is never written.

## F5 items proposed for R13-check (not added as tests here)

- A-17 (low storage) and A-25 (history wording): need a quota-limited volume / visual review.
- GUI text for F10 and the F12 size line need a screenshot check.
- A-14: the fix publishes the unshared settings (linked to the old add-ons) before applying and writes a
  log line saying how to restore them; there is no persistent on-screen banner, so a check should confirm
  the wording is enough for the user (a status field would be a small follow-up).
- A-36: the test covers newer-format shared data (nothing written, save/apply refused, update guidance);
  stale-application, competing old job and path relocation are not separately tested.

## Open issues

- F5 items above are not covered by new automated tests.
- Pre-existing warnings in `wow-sync-adapters/src/update_http.rs` are not mine and do not fail clippy.
