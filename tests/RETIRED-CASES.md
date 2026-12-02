# Retired required cases

Run 013 (R13-app). Retired by SPEC v2, D-35/D-36: the per-add-on sync model, its
`wow-sync-core`, `wow-sync-runtime` and `wow-sync-proto` crates and the pages built on
them were deleted. Behaviour that survives (variant identity, enrolment, publish and
restore safety) is covered by the `wow-sync-snap` cases in `tests/required-cases.toml`.

## Whole cases retired (139)

- `A-08:core` (12 test(s))
- `toc:core` (9 test(s))
- `A-23:core` (6 test(s))
- `A-09:core` (15 test(s))
- `hash:core` (3 test(s))
- `records:core` (7 test(s))
- `A-20:core-admit` (7 test(s))
- `A-07:core` (15 test(s))
- `A-04:core` (4 test(s))
- `A-21:core` (14 test(s))
- `A-22:core` (22 test(s))
- `A-20:core` (8 test(s))
- `A-24:core` (6 test(s))
- `A-43:core` (1 test(s))
- `A-06:slice` (1 test(s))
- `A-07:slice` (1 test(s))
- `A-08:slice` (1 test(s))
- `A-09:slice` (2 test(s))
- `A-21:slice` (1 test(s))
- `A-21:slice-native` (1 test(s))
- `A-46:slice` (4 test(s))
- `A-22:slice` (4 test(s))
- `A-20:slice` (1 test(s))
- `A-24:slice` (1 test(s))
- `R2-fix:core` (13 test(s))
- `R2-fix:slice` (7 test(s))
- `R2-fix3:core` (8 test(s))
- `R2-fix3:slice` (2 test(s))
- `R2-fix4:core` (1 test(s))
- `R2-fix4:slice` (1 test(s))
- `Q-21:core` (5 test(s))
- `Q-21:slice` (5 test(s))
- `R3-proto:model` (4 test(s))
- `R3-proto:notify` (4 test(s))
- `R3-ui-build:core` (3 test(s))
- `R3-ui-build:app` (11 test(s))
- `R4-core-contracts:same-release` (7 test(s))
- `R4-core-contracts:retirement-barrier` (5 test(s))
- `R4-core-removal:merge` (5 test(s))
- `R4-core-removal:stale-and-owed` (5 test(s))
- `R4-core-removal:ack-and-plan` (6 test(s))
- `R4-core-removal:observation` (7 test(s))
- `R4-core-removal:commands-and-rows` (2 test(s))
- `R4-core-settings:settings-core` (24 test(s))
- `R4-core-settings:rejection-rollback` (14 test(s))
- `R4-core-ops:code-choice` (7 test(s))
- `R4-core-ops:decide` (5 test(s))
- `R4-core-ops:retirement` (8 test(s))
- `R4-core-ops:runtime-routing` (6 test(s))
- `R4-integrate:ledger-and-state` (5 test(s))
- `R4-integrate:code-state-authority-index` (2 test(s))
- `R4-integrate:authority-plane-read-side` (3 test(s))
- `R4-integrate:authority-index-publish-and-mirror` (2 test(s))
- `R4-integrate:compose-constraints-and-removal-core` (6 test(s))
- `R4-integrate:composed-target-through-the-service` (5 test(s))
- `R4-integrate:control-commands-decide-retire-allow-again` (3 test(s))
- `R4-integrate:decision-item-producer` (2 test(s))
- `R4-integrate:keep-and-resume-commands` (1 test(s))
- `R4-integrate:re-enrollment-command` (1 test(s))
- `R4-integrate:removal-restore-command` (1 test(s))
- `R4-integrate:settings-commands-dispatch` (1 test(s))
- `R4-integrate:settings-apply` (4 test(s))
- `R4-integrate:rollback` (2 test(s))
- `R4-integrate:removal-replay` (2 test(s))
- `R4-integrate:settings-pause-resume-use-shared` (2 test(s))
- `R4-integrate:settings-choose-restore-confirm` (4 test(s))
- `R4-integrate:settings-policy-parts` (1 test(s))
- `R4-integrate:public-api-exports` (2 test(s))
- `R4-integrate:status-snapshot-data` (5 test(s))
- `R4-integrate:notify-update-diagnostics-wiring` (4 test(s))
- `R4-integrate:snapshot-settings` (2 test(s))
- `R4-integrate:snapshot-restore-data` (4 test(s))
- `R4-integrate:snapshot-settings-units` (2 test(s))
- `R4-integrate:snapshot-peers` (1 test(s))
- `R4-integrate:snapshot-available-accounts` (1 test(s))
- `R4-integrate:diagnostics-journals` (1 test(s))
- `R4-integrate:rollback-missing-files-visible` (3 test(s))
- `R4-integrate:local-recovery-points-restorable` (3 test(s))
- `R4-integrate:diagnostics-save-is-the-previewed-text` (2 test(s))
- `R4-notify-diag:notice-planner` (14 test(s))
- `R4-notify-diag:diagnostics-export` (10 test(s))
- `R4-app:feature-gating` (7 test(s))
- `R4-app:decisions` (6 test(s))
- `R4-app:computers-retire-join-allow` (7 test(s))
- `R4-app:rollback` (5 test(s))
- `R4-app:settings` (16 test(s))
- `R4-app:snapshot-connect` (3 test(s))
- `R4-app:headline` (1 test(s))
- `R4-app:removed` (3 test(s))
- `R4-app:about-diagnostics` (5 test(s))
- `R4-app:attach-os-services` (1 test(s))
- `R4-app:minor-fixes` (6 test(s))
- `R4-app:local-recovery` (5 test(s))
- `R4-app:change-decision` (2 test(s))
- `R4-app:notices` (6 test(s))
- `Q-77:cap` (2 test(s))
- `RV-04:uninstall-restore` (7 test(s))
- `R5-check-F1:uninstall-converges` (1 test(s))
- `RV-04:restore-code-from-manifest` (5 test(s))
- `RV-04:restore-refusals` (4 test(s))
- `RV-04:restore-progress` (6 test(s))
- `RV5-01:failed-restore-is-unavailable` (2 test(s))
- `RV5-07:uninstall-restore-identity-boundary` (1 test(s))
- `R5-decide:local-only-version-q88` (3 test(s))
- `R5-decide:data-at-risk-producer` (3 test(s))
- `R5-decide:diagnostics-fingerprints-and-commit` (3 test(s))
- `R5-app:keep-reason` (1 test(s))
- `R5-app:diagnostics-new-file` (2 test(s))
- `R5-app:q77-banner-gone` (2 test(s))
- `R5-app:q88-local-only` (2 test(s))
- `R5-app:data-at-risk` (1 test(s))
- `R5-app:no-release-neutral` (1 test(s))
- `R5-app:restore-confirm-result` (2 test(s))
- `R5-app:restore-progress` (2 test(s))
- `R5-app:removed-without-active` (1 test(s))
- `R6-gate:marker-policy` (5 test(s))
- `R6-gate:forever-toc-profile` (8 test(s))
- `R6-gate:first-run-loses-nothing` (10 test(s))
- `R6-app:plain-refusals` (2 test(s))
- `R6-app:test-mode-gui` (7 test(s))
- `R6-app:setup-finish` (1 test(s))
- `R6-settings:uninstall-removes-and-restores-settings` (2 test(s))
- `R7-sync:unrecognised-by-content` (32 test(s))
- `R9-app:startup-and-panic-resilience` (5 test(s))
- `R9-app:round4-service-options-and-quit-sheet` (2 test(s))
- `R9-decide:conflicting-keeps` (15 test(s))
- `R10-app:change-history-and-live-progress` (24 test(s))
- `R10-history:change-history-and-progress` (29 test(s))
- `R11-app:guided-settings-offer-and-status` (7 test(s))
- `R12-runtime:prompt-quit` (3 test(s))
- `R12-runtime:periodic-log-lines-and-wrapper` (3 test(s))
- `R12-runtime:computer-and-group-operations` (5 test(s))
- `R12-runtime:review-fixes` (16 test(s))
- `R12-app:quit-explains-itself-and-tray-is-stable` (7 test(s))
- `R12-app:computer-and-group-confirmations` (13 test(s))
- `R12-app:progress-text-and-combined-records` (2 test(s))
- `R12-app:settings-source-card-and-postponed-wording` (4 test(s))
- `R12-app:planned-publish-totals-checked-wording` (2 test(s))
- `R12-app:g4-unshared-settings-headline` (1 test(s))

## Cases kept with some tests removed (18)

- `R3-ui-build:runtime`: removed `control::tests::pause_persists_across_a_restart_until_resumed`, `control::tests::a_damaged_pause_file_holds_sync_and_is_an_error_not_a_time`, `control::tests::quit_waits_for_the_safe_point`, `control::tests::quit_is_immediate_when_idle_and_cancel_keeps_running`, `control::tests::settings_default_off_and_round_trip`, `control::tests::activity_is_newest_first_and_tolerates_old_lines`, `detail::tests::colour_codes_are_not_part_of_a_title`, `e2e::tests::typed_rows_use_titles_and_names_and_never_ids`, `e2e::tests::a_sync_cycle_is_recorded_in_the_activity_log`, `e2e::tests::pause_is_computer_wide_and_survives_a_restart`, `e2e::tests::ambiguity_status_names_versions_and_computers`, `e2e::tests::running_game_headline_and_applied_line_name_source`
- `R3-fix:app`: removed `model::tests::every_decision_reason_has_its_own_build_free_wording`, `model::tests::last_check_text_uses_the_scheduler_or_says_unavailable`, `model::tests::interrupted_text_follows_core_and_differs_by_cause`, `model::tests::next_step_text_is_core_s_for_other_actions`, `model::tests::a_missing_candidate_version_reads_not_available_never_blank`, `model::tests::the_paused_hint_never_promises_zero_while_an_update_waits`, `model::tests::every_decision_reason_has_distinct_build_free_wording`, `detail::tests::this_computer_confirms_only_applied_or_in_sync_packages`
- `R4-core-contracts:journal-point-ledger`: removed `records::contract_tests::journal_kind_action_table`, `records::contract_tests::v1_journal_with_a_remove_action_is_rejected`, `records::contract_tests::dropping_a_folder_is_not_v1_expressible`, `records::contract_tests::slice_decoder_reports_major_2_and_new_decoder_reads_both`, `records::contract_tests::journal_v1_and_v2_golden_bytes`, `records::contract_tests::paired_is_derived_for_every_row`, `ledger::tests::golden_bytes_and_name_is_the_hash`, `ledger::tests::bad_copy_is_skipped_and_a_good_copy_is_used`, `ledger::tests::a_reference_of_the_wrong_kind_is_invalid`, `ledger::tests::historical_membership_and_non_member_retirement`, `ledger::tests::records_above_a_retirement_cutoff_are_invalid_in_any_order`, `ledger::tests::segments_reload_past_sixteen_mib`
- `R4-core-contracts:executor-v2-and-ledger-writers`: removed `exec::tests::v2::crash_slots_recover_to_exactly_old_or_new_for_every_kind`, `exec::tests::v2::crash_during_recovery_is_reentrant_for_every_kind`, `exec::tests::v2::every_kind_applies_and_writes_its_reserved_records`, `exec::tests::v2::the_reserved_bytes_are_written_after_verify_not_before`, `exec::tests::v2::mixed_update_drop_uses_one_v2_journal_and_recovers_from_each_slot`, `exec::tests::v2::pure_code_apply_still_writes_a_v1_journal`, `exec::tests::v2::changed_settings_file_replans_without_touching_live`, `exec::tests::v2::a_running_game_stops_a_remove_without_a_live_change`, `exec::tests::v2::an_unsupported_port_fails_before_any_live_change`, `ledger::tests::journal_removals_must_be_valid_and_name_every_remove_folder`, `ledger::tests::readd_after_1024_issuers_moves_seen_into_parts_and_waits_for_every_part`, `ledger::tests::readd_with_unreadable_issuer_indexes_lists_every_record_in_extra_parts`, `ledger::tests::a_policy_of_5000_folders_round_trips_in_parts_and_a_duplicate_is_policy_body`, `ledger::tests::index_chain_replaces_a_partial_head_and_reports_a_broken_chain_without_forgetting`, `ledger::tests::golden_bytes_of_every_remaining_kind_part_and_index_chunk`, `records::contract_tests::pending_report_v2_is_replaced_by_the_slice_and_never_enters_a_state`, `ids::tests::nfc_collision_and_case_only_difference_are_diagnosed_and_not_matched`, `control::tests::an_undecodable_journal_is_listed_by_name_and_the_known_ones_are_kept`, `ledger::tests::the_ledger_barrier_gates_member_states_end_to_end`, `effects::tests::a_v2_apply_with_a_remove_and_settings_runs_through_the_real_effects`, `effects::tests::a_settings_only_apply_changes_just_the_file_and_keeps_the_old_copy_for_recovery`, `effects::tests::a_crash_at_every_effect_recovers_to_exactly_old_or_new_with_the_real_adapters`
- `R4-core-settings:adapters-and-cycle`: removed `settings_cycle::tests::a_failing_store_records_no_state`, `settings_cycle::tests::the_apply_plan_is_settings_only_with_the_scanned_expectation`, `settings_cycle::tests::without_a_cap_nothing_syncs_and_a_file_changed_after_the_scan_is_not_stored`, `settings_cycle::tests::the_scope_reads_only_owned_files_and_a_capture_stores_blob_then_manifest`
- `R11-runtime:settings-reasons-and-safety`: removed `e2e::tests::a_character_missing_here_waits_and_is_never_created_and_a_big_unit_says_so`, `e2e::tests::with_the_game_running_settings_wait_and_nothing_is_applied`, `e2e::tests::one_missing_character_waits_alone_and_everything_else_still_applies`, `e2e::tests::a_variable_declared_by_two_addons_is_owned_by_several_and_publishes_nothing`, `e2e::tests::settings_progress_counts_units_names_the_addon_and_the_origin_when_applying`, `e2e::tests::becoming_master_publishes_nothing_and_share_now_publishes_the_listed_units`, `e2e::tests::a_local_edit_that_is_not_shared_is_local_different_not_syncing`, `e2e::tests::a_zero_byte_file_next_to_a_backup_is_suspect_and_never_published`, `e2e::tests::a_copy_replaced_by_the_masters_is_listed_restorable_and_survives_later_applies`, `e2e::tests::old_settings_copies_are_pruned_to_the_retention`, `e2e::tests::a_settings_note_never_names_an_account_realm_or_character`, `settings_cycle::tests::a_file_still_changing_across_the_settle_wait_is_suspect_and_a_stable_one_is_not`, `effects::tests::a_settings_failure_names_no_account_realm_character_or_path`, `exec::tests::v2::settings_and_code_recovery_points_never_evict_each_other`, `plan::tests::lazy_publish_yields_the_same_objects_as_the_full_plan`, `e2e::tests::change_history::explicit_pushes_and_peer_applies_are_recorded_with_versions_size_and_identity`, `e2e::tests::change_history::share_these_now_ticked_at_consent_pushes_the_first_captures_once`, `settings_cycle::tests::the_settings_path_never_reads_a_whole_file_into_memory`, `e2e::tests::the_shared_folder_drops_old_unreferenced_settings_copies_and_keeps_the_retained_three`, `e2e::tests::a_recent_settings_copy_is_never_swept_even_when_nothing_retains_it`, `e2e::tests::change_history::a_share_from_a_computer_that_is_not_master_says_shared_from_here`, `e2e::tests::a_reused_old_copy_starts_its_age_again_when_content_returns_to_it`, `e2e::tests::cleanup_keeps_every_copy_a_recent_revision_record_names_even_if_unread_here`, `e2e::tests::a_revision_whose_copy_is_missing_waits_truthfully_and_applies_when_it_returns`, `e2e::tests::settings_history_does_not_offer_a_copy_the_shared_folder_has_lost`, `e2e::tests::only_the_master_shares_in_bulk_but_any_computer_may_push_one_unit`, `e2e::tests::pausing_all_settings_persists_covers_later_addons_and_resumes`, `e2e::tests::a_master_restore_after_a_decision_does_not_create_a_decision_between_its_own_copies`, `e2e::tests::g13_a_restore_right_after_choosing_the_peer_copy_converges_without_a_republish`, `e2e::tests::g13_a_restore_after_the_choice_was_applied_converges_without_a_republish`, `e2e::tests::g13_a_restart_between_the_selection_and_its_apply_still_converges_without_a_republish`, `e2e::tests::a_master_edit_made_after_its_own_restore_is_published_not_reverted`, `e2e::tests::a_master_edit_that_equals_an_older_shared_version_is_offered_not_reverted`, `e2e::tests::g16_the_headline_is_not_up_to_date_until_an_accepted_choice_is_applied`, `e2e::tests::g18_repeated_choose_restore_cycles_do_not_retain_heap_per_cycle`, `e2e::tests::a_master_restore_then_a_choice_leaves_both_computers_on_the_selected_bytes`, `e2e::tests::history_entries_carry_origin_source_size_and_sequence`, `e2e::tests::two_addons_declaring_one_variable_both_get_rows_even_without_their_own_files`, `e2e::tests::a_settings_record_is_found_by_the_addons_own_folder_name`, `e2e::tests::the_snapshot_units_carry_the_heads_choose_takes_and_the_history_restore_takes`, `e2e::tests::two_addons_declaring_one_variable_with_different_bytes_are_owned_by_several_from_the_first_pass`, `e2e::tests::the_diagnostics_export_with_settings_on_names_no_account_realm_character_or_path`, `records::tests::tree_records_decode_directly_with_the_same_bytes_and_the_same_rejections`, `records::tests::a_scanned_path_and_its_inventory_entry_share_one_allocation`
- `R4-integrate:diagnostics-environment`: removed `e2e::tests::the_diagnostics_export_reports_the_environment_the_adapters_read`
- `R4-notify-diag:update-notice`: removed `updates::tests::notice_event_is_raised_once_per_release_tag`
- `R7-setup:discovery`: removed `setup::tests::a_picked_folder_not_reported_by_dropbox_is_a_warning_not_a_refusal`
- `R7-setup:picker-and-log`: removed `setup::tests::the_empty_state_says_what_to_do_in_plain_words`, `setup::tests::a_chosen_install_root_adds_its_variants_and_selects_the_first`, `setup::tests::a_folder_with_no_game_in_it_is_refused_with_its_path`, `setup::tests::a_chosen_dropbox_folder_keeps_the_shared_folder_inside_it`
- `R7-sync:toc-header`: removed `toc::tests::oversized_toc_is_read_from_its_header`, `toc::tests::cut_inside_a_multibyte_character_keeps_the_header`, `toc::tests::header_beyond_the_window_is_not_selected`, `toc::tests::oversized_toc_is_error`
- `R8-fix:setup-inspection`: removed `backend::tests::quit_does_not_wait_behind_a_running_read_only_inspection`, `backend::tests::a_cancelled_or_replaced_inspection_never_publishes_for_the_wrong_target`, `setup::tests::a_usable_install_is_listed_and_selected_before_a_refused_one`, `setup::tests::long_checks_show_how_many_files_were_read`, `e2e::tests::quit_abandons_a_slow_sync_status_and_enroll_scan_within_a_bound`, `e2e::tests::a_write_in_progress_finishes_whole_even_when_quit_is_requested`, `backend::tests::a_check_that_ends_with_a_result_after_cancel_or_replace_publishes_nothing`, `backend::tests::a_check_that_panics_ends_as_an_error_and_stops_its_ticker`, `backend::tests::enroll_uses_only_the_digest_of_the_folder_it_was_checked_for`, `setup::tests::a_result_lands_only_on_its_own_row_and_an_unlisted_target_changes_nothing`, `setup::tests::a_row_that_starts_a_new_check_drops_what_the_old_one_said`, `backend::tests::keep_running_after_quit_leaves_a_stopped_setup_actionable_and_clears_the_flag`, `model::tests::a_quit_during_setup_never_opens_a_sheet_that_setup_cannot_draw`, `setup::tests::a_chosen_root_selects_its_usable_variant_not_a_refused_one_listed_first`
- `R9-app:responsive-honest-app`: removed `backend::tests::every_group_result_gets_a_log_line_without_paths`, `model::tests::an_unavailable_add_on_names_who_has_not_shared_and_stops_promising_downloads`, `computers_ui::tests::a_peer_on_another_version_is_called_out_and_a_matching_one_is_not`
- `R9-app:round3-robustness`: removed `backend::tests::after_a_panic_the_service_is_reopened_from_disk`, `backend::tests::a_saved_target_without_a_loadable_enrollment_offers_setup_and_does_not_enroll`, `world::tests::checking_does_not_hide_a_provider_error`
- `R9-app:round5-close-and-check-all-persist`: removed `app::close_tests::closing_the_set_up_screen_hides_without_a_sheet_the_setup_pages_cannot_draw`
- `R12-runtime:fast-publish-and-progress`: removed `tracking::tests::publishing_progress_names_the_addon_and_counts_bytes`, `changes::tests::many_names_read_as_a_count_and_a_few_names`
- `R12-app:log-paths-redacted-and-lookups-do-not-interrupt`: removed `backend::tests::looking_things_up_never_interrupts_a_running_pass`
- `R12-app:check1-legacy-log-redaction-publish-wording-window-quit`: removed `progress_ui::tests::headline_text_for_each_phase`, `app::close_tests::the_window_quit_button_is_named_quit_at_both_widths`, `app::close_tests::only_the_main_window_can_start_a_quit_by_closing`

## Re-pointed to snapshot-model tests (R13-fix1)

- `R-02:core` -> `R-02:snap` (variant identity, `wow-sync-snap::variant`). Eleven tests: the recognised, refused and
  confirmation-required cases, "Forever" is not Classic Era, and a refused verdict can never be
  confirmed. Not ported because the behaviour no longer exists in snap: layout assessment, add-on
  mapping and duplicate-folder handling (snapshots carry whole folders, SPEC v2).
- `A-46:core` and `A-46:slice` -> `A-46:snap` (unfamiliar-client enrollment needs guided identity and
  safe-scope validation). Seven tests, including a changed build, folder or product stopping an
  enrolled version.

## Behaviour kept from retired cases (R13-fix1)

| Retired test | Decision | Current test (required case) |
| --- | --- | --- |
| `after_a_panic_the_service_is_reopened_from_disk` | New test; behaviour added to `Service` | `service::tests::a_panic_in_a_command_is_reported_and_the_service_keeps_working` (`R13-fix1:engine-progress-setup-and-recovery`) |
| `a_saved_target_without_a_loadable_enrollment_offers_setup_and_does_not_enroll` | New test; behaviour added to `Engine::reload` and `Setup::open` | `snap_an_unreadable_enrollment_starts_unenrolled_and_offers_setup_again` (same case) |
| lookups never interrupt a running pass | New test | `service::tests::looking_things_up_never_waits_for_or_interrupts_a_running_pass` (same case) |
| `a_check_that_panics_ends_as_an_error_and_stops_its_ticker` | New test; `Backend::run` catches the panic | `backend::tests::a_command_that_panics_reports_an_error_and_frees_the_buttons` (`R13-fix1:app-wording-and-buttons`) |
| `every_group_result_gets_a_log_line_without_paths` | Re-pointed | `app::tests::the_action_log_names_only_the_kind_and_never_a_name_or_path` (`R13-app:window-close-and-quit`); the engine log lines carry sizes and short ids only |
| the quit button naming | New test, one shared label | `model::tests::ending_the_program_is_always_named_quit` (`R13-fix1:app-wording-and-buttons`) |
| only the main window can start a quit by closing | Re-pointed | `app::tests::closing_the_set_up_screen_hides_and_the_main_window_follows_its_preference` (`R13-app:window-close-and-quit`) |
| headline text per phase | Re-pointed | `model::tests::each_headline_state_reads_from_the_status_alone` (`R13-app:status-and-tray-rules`) |
| `checking_does_not_hide_a_provider_error` | Truly retired: the world/observation model it tested is deleted; a provider error now shows as the variant's `last_error` headline (`each_headline_state_reads_from_the_status_alone`) | - |
| per-add-on rows (`an_unavailable_add_on_...`, `a_peer_on_another_version_...`) | Truly retired: there are no per-add-on rows in SPEC v2; a peer on another version is refused by `snap_unfamiliar_version_needs_confirmation_and_product_mismatch_is_refused` | - |