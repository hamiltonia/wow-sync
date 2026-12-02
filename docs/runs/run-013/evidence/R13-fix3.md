# R13-fix3 evidence (N1–N5)

Branch `run013/R13-fix3` from main 2a7aa7d. Synthetic data only; no app launch and no lab was needed
(all checks are engine tests and model tests). Verify: `cargo xtask verify --tier offline` PASS
(fmt, clippy, test, required-cases, deny, markdown-links) and `--tier native` PASS, no assertion
removed or case skipped.

## Per-item status

| Item | Status | Tests |
|---|---|---|
| N1 deliberate large deletion shareable | Fixed | `r13fix3_n1_a_confirmed_share_publishes_a_deliberate_large_deletion`, `r13fix3_n1_save_addons_never_shares_lost_settings_and_asks`, `r13fix3_n1_applying_the_groups_settings_brings_them_back`, `r13fix3_n1_sharing_is_refused_when_nothing_changed`, `model::tests::r13fix3_n1_the_share_confirmation_names_the_counts_and_history`; updated `r13fix2_f2_save_with_a_lost_settings_folder_keeps_the_group_settings` |
| N2 lost folder never a conflict / empty group state | Fixed | `r13fix3_n2_a_missing_settings_folder_never_becomes_a_conflict_or_an_empty_group_state`, `r13fix3_n2_keep_mine_refuses_lost_settings` |
| N3 rollback deleted post-crash files | Fixed | `r13fix3_n3_settings_written_after_a_crash_are_kept_when_recovery_rolls_back` (apply and undo, every crash step) |
| N4 crash tests did not model a real crash | Fixed | rewritten `r13fix2_f3_a_crash_at_any_step_of_an_apply/undo_leaves_folders_whole` |
| N5 stuck conflict, "Up to date" after refusal | Fixed | `r13fix3_n5_a_conflict_with_no_current_settings_is_cleared_not_stuck`, `r13fix3_n5_a_refused_save_never_reads_up_to_date` |

Registered in `tests/required-cases.toml` section R13-fix3 (n1, n2, n3, n4, n5).

## What changed

- **N1.** `VariantStatus.settings_lost: Option<SettingsLost { was, now, group }>` (`removed()` = group − now),
  reported from `finish_view` on every decide path. The automatic F2 safeguard is unchanged: nothing is
  shared on its own. New `Engine/Service::share_settings_as_is` publishes this computer's settings as they are
  (through a pending conflict when there is one); the old settings stay in History. Save add-ons while lost
  now returns `NeedsChoice` and publishes nothing (it no longer silently reuses the last settings).
  New GUI actions: Apply the group's settings (`apply_current`, which had no button before) and Share
  (confirmation first).
- **N2.** `decide` runs the lost check before recording a conflict; Keep mine refuses lost settings
  unless it comes from the confirmed share action.
- **N3.** Each swap journal entry stores an expected manifest. Rollback moves a live folder to the discard
  area only when it still equals what the swap put there; otherwise it is kept at
  `<variant>\.wowsync\backups\recovered-<op>-<kind>` and a warning names it.
- **N4.** After an injected crash the engine is inert (`ensure_alive`): `tick`, `operation`, journal saves
  and undo do nothing, as in a dead process. Tests do one call, check the journal is untouched, restart,
  sync, and assert whole old/new state, resolved journal, no orphan backup folders, and Undo reaching the
  old state.
- **N5.** `reconcile_conflict` clears a conflict when the group has current add-ons but no complete current
  settings (mine stays in History, marked resolved). The general test asserts every refused save keeps a
  non-"Up to date." headline.

## Decisions and alternatives

- Lost-settings share as an explicit action with counts, rather than lowering the threshold or a
  "don't warn again" flag: keeps the automatic safeguard and makes the deletion a confirmed, visible act.
- Save add-ons refuses (`NeedsChoice`) while lost, rather than saving add-ons and keeping the group's
  settings (old F2 behaviour): that hid the choice and, with no base snapshot, saved empty settings.
- Conflict is not recorded for lost settings, rather than recording and later filtering: avoids publishing
  an empty Conflict copy.
- N5 clears only when current add-ons exist (not on a transient empty listing).
- N3 keeps unexpected live data rather than deleting; alternative of prompting was rejected because the
  recovery runs unattended at start-up.
- A deliberately shared 0-file snapshot still hits peers' F2 apply guard (they keep their own settings and
  see a problem) because the format is unchanged; that message now says "Save add-ons to share yours".
- Sharing when the group's settings are newer than this computer's base is allowed after confirmation;
  the newer group settings remain in History.

## GUI text added (for R13-check to confirm on screen)

Lost-settings box on the variant card (title/aria "This computer's settings look lost"):
"This computer has {now} settings files; the group has {group}. Nothing was shared. Choose what should
happen." Buttons: "Apply the group's settings", "Share this computer's settings as they are".
Confirmation: "Share this computer's settings as they are? {removed} files will be removed from the settings
of every computer in the group (this computer has {now}; the group has {group}). The previous settings
stay in History, where you can restore them." Confirm button "Share these settings". Notes: "The group's
settings were applied here." / "This computer's settings were shared with the group."
Problem line: "Your settings folder is missing or nearly empty ({now} files here, it had {was}), so it was not
shared. Apply the group's settings to bring yours back, or share this computer's settings as they are to
remove those files for every computer." Save refusal: "Your settings folder looks lost, so nothing was
saved. Choose first: …". Recovery warning: "Files that appeared after an interrupted update were kept in
{path}. Delete them when you no longer need them."

## Open issues

- The GUI box was verified by compile, model test and engine tests only; no on-screen check (R13-check
  should confirm the layout and the confirmation sheet).
- The N3/N4 tests were not run against the pre-fix engine (the changes are interdependent); the failing
  behaviour they cover is the one captured in `R13-recheck.md`.
- `recovered-*` backup folders are only reported, never pruned automatically.
