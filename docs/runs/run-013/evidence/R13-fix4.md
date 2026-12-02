# R13-fix4 evidence

Branch `run013/R13-fix4` (from main 5fb8b11). Synthetic data only. The real exe was run once for
`--help`/`--version`, with `--dev` and install/state/provider all inside `D:\WoWSyncLab\R13-fix4`;
the state folder stayed empty and no process was left. No owner state was read.

## Per-item status

| # | Item | Status | Tests |
|---|------|--------|-------|
| 1 | `--help`/`--version` start nothing; unknown options refused | Done | `tests::r13fix4_help_and_version_answer_without_starting`, `tests::r13fix4_unknown_options_are_refused_and_real_ones_run`; real-exe lab run (empty state) |
| 2 | Upgrade shows setup | Done | `r13fix4_i2_a_v041_enrollment_opens_straight_into_the_enrolled_app`, `..._an_upgrade_that_cannot_finish_writes_nothing_and_says_why`, `..._a_config_written_at_the_doubled_folder_is_redone` |
| 3 | Quit hang | Hardened; hang not reproduced | `r13fix4_i3_cancelling_a_save_...`, `r13fix4_i3_once_quit_is_confirmed_no_new_work_starts_and_cancel_is_not_reset` |
| 4 | G5 unshared settings relinked | Done | `r13fix4_i4_unshared_settings_whose_addons_were_pruned_are_kept_aside_not_relinked` |
| 5 | G2 retention overshoot | Done | `r13fix4_i5_defaults_hold_three_and_five_and_lowering_retention_prunes_now` |
| 6 | G3 messages name absent buttons | Done | `model::tests::r13fix4_g3_every_message_names_only_actions_that_are_on_screen` |
| 7 | G6 raw ids | Done | `model::tests::r13fix4_g6_history_rows_name_a_snapshot_by_kind_computer_and_local_time` |
| 8 | Free-space check | Done | `r13fix4_i8_a_save_and_an_apply_are_refused_when_the_drive_is_nearly_full` |
| 9 | Quiet-check timing, dev only | Done | `r13fix4_i9_a_quiet_check_is_timed_only_in_dev_mode` |

All are registered in `tests/required-cases.toml` (section R13-fix4). Tests for items 4 and 5 were
not separately shown failing on the old code in this run (not run); items 2, 3, 6, 8 and 9 depend
on new code/APIs and cannot compile without the fix.

## Item 2 root cause

The normal start ran `Engine::open` -> `reload()`, which read `snap-config.json` before any
migration, so the window showed "Set up this computer". Migration only ran later in
`Setup::open`; `--dev` called `dev_enroll` -> `Setup::open` first, which hid it in R13-check.
Second bug: v0.4.1's `shared_root` is `<Dropbox>\WoW Sync` with data in `<shared_root>\WoWSync\groups\<id>`;
`migrate_v04` treated it as the Dropbox folder and wrote v2 data to `<Dropbox>\WoW Sync\WoW Sync\<group>`.
Fix: `reload()` migrates; `v04_root`/`dropbox_of_v04` derive the right folder; `is_doubled_upgrade`
repairs a config pointing at the doubled folder only if that group's v2 folder holds nothing but `computers`.

## Decisions (alternatives)

- Migrate inside `reload()` (alt: have the app call `Setup::open` first - fragile, two entry points).
- Preserve unshared settings as a `Preserved` snapshot, no relink (alt: refuse forever - leaves the
  settings stuck with no visible copy).
- Retention protection now by `referenced_unix_ms` set when a newer snapshot refers to it, for 1 h
  (alt: desc mtime - kept every fresh snapshot, the G2 overshoot). Linked add-ons of kept settings
  are still kept, so add-ons may exceed 3 up to the settings count (5).
- Lowering retention prunes at once.
- Free space: refuse when needed (raw/2, apply = sum of sizes) + 256 MiB exceeds free; an unreadable
  figure never blocks (alt: exact estimate - not possible before compression).
- Names use the local time offset (new `sysinfo::local_offset_minutes`).
- Quiet-check timing logged via `Hub.dev_timing`, set from `--dev`.
- `KEEP_FIRST` reworded to avoid the verb "keep" so the message/button test stays strict.
- `offered_actions`/`unoffered_actions` are test-only helpers (pages.rs uses the `ACT_*` labels).

## GUI text added or changed

- Setup page: "Your earlier setup could not be carried over, so it must be set up again. {why}".
- `--help` text; `--version` "WoW Sync 0.5.0"; unknown-option / missing-value messages.
- Lost settings: "Choose Apply the group's settings ... or Share this computer's settings as they are ..."
  (removed "Save or discard them first", "take the group's settings"); `LOST_SAVE_REFUSED`,
  `LOST_SHARE_REFUSED`, `ADDONS_NOT_SAVED`, `GROUP_SETTINGS_EMPTY`, `CONFLICT_FIRST`,
  `KEEP_FIRST` ("The group's settings changed too. Choose between the two sets of settings first.") in `messages.rs`.
- Log lines use names ("settings from LENOVOFISH, 2 Dec 03:41") for Saved/Shared/Applied/Kept/Restored.
- History rows: title plus muted detail (size, files, age, "goes with ...", flags, kept reason, "id <short>").
- Overview Add-ons/Settings lines no longer have the "Add-ons:/Settings:" prefix.
- "Your settings changed, but the add-ons they go with are no longer kept. They were kept in History and not shared."
- Kept reasons: "kept from {computer}, add-ons no longer available"; "...before a newer save replaced it";
  "kept until you choose between the two settings"; "kept: an unresolved conflict is about it";
  "kept: settings that are kept go with it"; "kept: the settings before the latest restore";
  "kept for now: a newer snapshot refers to it"; "kept beyond the usual number".
- "Not enough free disk space for {what}: about X are needed and Y are free on the drive that holds {dir}. Free some space and try again; nothing was changed."
- Dev only log: "dev: quiet check of {label} took N ms".

## Open issues

- OD-7: the owner's real state may already hold a `snap-config.json` (and possibly a peer file in
  Dropbox at the doubled path) from the earlier bare `--help`. Not inspected; owner decision. The
  repair fires only under the documented condition.
- Item 3: the owner-size hang was not reproducible through the engine API; the fix is defensive
  (stop request blocks new work, cancel not reset, cancelled reads fail instead of spinning).
- D: free space was below the 20 GB target (about 7 GB) throughout; no large archives were made.
- Test `r13fix2_f9_...` setup changed to stamp `referenced_unix_ms` instead of desc mtime; assertions unchanged.
- Space estimates are heuristic.
- Item 4's History row shows the Preserved settings linked to the old add-ons when those are still kept.
