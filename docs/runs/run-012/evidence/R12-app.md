# R12-app evidence

Branch `run012/R12-app` (from main e176d75, merged with main da479d9). Environment: Windows 11, debug build,
lab under `D:\WoWSyncLab\R12-app\` (synthetic `_forever_` install, lab provider and state; every launch used
`--dev --install --state --provider` and `WOWSYNC_LOG` in the lab).

## Quit root cause

Strong hypothesis, **not reproduced live on the old build** (no e176d75 build was made): `refresh_tray` rebuilt
the whole tray menu with fresh menu ids whenever the tray key changed, and the key included the headline text,
which changes with every progress step of a long pass. A menu replaced while its popup is open drops the click, so
no `tray: quit` line is written. Contributors: `tray_event` returned silently without a tray; in setup mode
`quit_sheet_for` gave no sheet and only the main view drew sheets; quit actions were not logged.

Fix: tray items are created once and updated in place; every tray click and quit step is logged; Quit begins at
once and shows a live "Finishing: <step>" sheet (also in setup) with "Keep running" (which now also calls the
hub's `cancel_quit`); a 1 s fallback opens the sheet if a quit is still pending.

Live confirmation on the new build (Ctrl+Q; a tray popup cannot be driven with UI Automation): during a 7.1 GB
"Publishing BigFive: 49 of 1,867 files in this pass" pass, `app.log` shows `act Quit`, `quit requested (quit
chosen)`, `quit: waiting, Finishing: Publishing BigFive: 49 of 1,867 files in this pass, 180.0 MB of 7.1 GB. WoW
Sync will close when it's safe.`, then the **hub's own lines** `quit requested` and `ready to quit after 72 ms`
(now reaching the app log through `set_log_sink`), `quit: safe to stop, exiting`. The process exited at once, so
the "still waiting" sheet was not capturable on screen (covered by model tests); the tray popup was not driven.

## Done

- Progress text (all from `progress_ui::text`): "Checking files: N of N", "Publishing BigFive: 27 of 1,867
  files in this pass, 92.0 MB of 7.1 GB". Never "Waiting"/"Sync now" while a pass runs.
- Hub wiring: `set_log_sink` (app log, not History), `request_quit`, `quit_ready`, `cancel_quit`, `quit_wait`
  text in the Quit sheet.
- Log tab, now following a replaced log whose new file is already longer than the old offset (first-bytes check).
- Computer and group panel against the real runtime: shows folder, game version, group, computers, groups
  (`computer-and-group-real.png`, lab data). Confirmations:
  - an unfamiliar WoW folder (`needs_guided_confirmation`) and every group switch need the identity and scope
    boxes ticked (setup wording, with eligible/blocked counts); the confirm button stays disabled until then, and
    the runtime receives exactly the ticked flags and the digest;
  - a cross-variant switch or a folder of another variant shows a refusal with no confirm button;
  - the switch text says local group files are archived, not deleted, and history is kept.
- `history_ui::what_text` for combined records no longer empty.
- Version 0.4.1, `docs/release/v0.4.1.md` (known limits included), required-cases section `R12-app`.

## Not verified live

The native folder picker cannot be driven by UI Automation, so the guided confirmation card with ticks, the
cross-variant refusal and a real group switch were checked only through the pure model tests
(`computer_group::tests`) and the runtime's own tests, not clicked in the app. No Quit-sheet-while-waiting
screenshot (see above).

## "1,063 files" while one add-on publishes

Explained, not a bug: the runtime's `PublishProgress` counts files for the whole pass; the name is the add-on being
sent now. The text now says "in this pass" when a name is shown ("Publishing BigFive: 27 of 1,867 files in this
pass"). Test: `progress_ui` publishing-with-name test.

## Round 10 (R12-check round 2: G4 app side)

When a settings unit is `LocalDifferent` (changed here, not shared), the
"up to date" headline is replaced by "Settings changed here \u2014 not shared
yet" (tone Help); `settings_ui::unshared_changes_headline`, used in
`model::headline` only where it would have said "up to date". Test
`unshared_local_changes_never_read_as_up_to_date`; mutation (keep the
up-to-date text) fails it. Requests to runtime: none.

## Round 9 (planned publish totals)

Runtime (369ceb0) makes `items_total`/`bytes_total` planned totals during
`Phase::Publishing`. `publish_total_is_planned` is now true for that phase;
headline: "Publishing BigTwo: 313 of 35,743 files checked, 1.1 of 3.5 GB".
Non-planned totals keep "Publishing X: 682 files, 14.8 MB sent so far".
"N of N" shows only when done equals the planned total (test).
Overview, tray tooltip and Quit sheet all read `ProgressView.text`; test
`model::tests::overview_tray_and_quit_sheet_use_the_same_publishing_wording`.

Mutation checks (both fail `headline_text_for_each_phase`): planned flag forced
false; " checked" wording removed. Requests to runtime: none.

## Round 8 (R12-check: G1, G3, window Quit)

- G1: `LogTail` passes every line through `diag_log::redact_for_display` (chosen roots, profile, other paths, WTF
  names) as it is read, so old lines are redacted in the tab and in Copy. Test plants WoW/provider roots, a quoted
  spaced path and a spaced account/realm.
- G3: publishing headline is "Publishing X: 682 files, 14.8 MB sent so far"; "of N" only when
  `publish_total_is_planned` says so. It returns false until the runtime provides a planned/incremental marker
  (request: relay field names, then wire it there).
- Window Quit: "Quit WoW Sync" button at the bottom of the sidebar and on the starting/set-up screens; closing the
  set-up window still hides (`close_step`). Lab (A, --dev, run18): during an active publishing pass the window Quit button was found
  by UI Automation, invoked, and the app exited ("quit requested ... safe to stop, exiting"). Screenshot of the busy
  window failed (window handle hidden); not claimed.
- Mutations (each failed its test, reverted): no display redaction, planned always true, Quit label changed.

## Round 7 (FC-1)

- Account and realm folders under `WTF\Account\` are redacted per path component (end at a separator, quote or
  bracket, not whitespace); only a character folder, which has no spaces, also ends at whitespace.
  Test `spaced_account_and_realm_folder_names_are_hidden_whole` (both slash styles). Mutation (whitespace ends every
  segment) fails it; reverted.
- Known limits added to the release notes (first-sync recheck, bare names, missing choice file).

## Round 6 (RR-3, rest of F-4)

- Chosen roots are matched by prefix, ignoring case and slash style (mixed styles too), spaces included, and only
  at a path boundary. Other absolute paths (drive or UNC, also after a quote or bracket) are hidden to their end:
  a quoted path to its closing quote, otherwise to an unmatched `)`, a quote, or `: `, `; `, `, `; unbounded runs
  to end of line.
- `adopt` (after a successful WoW or Dropbox folder change) registers the new roots at once.
- Folders under `WTF\Account\` are shown as `<account>\<realm>\<character>` by position, in any slash style
  (the app has no scanned names, so this is structural). A name that appears outside a path is not covered.
- Mutations (each failed the named tests, then reverted): whitespace-ended path, add_root ignoring new roots,
  no WTF pass, slash-sensitive match, no boundary check. The `adopt` call itself is not unit-tested (closure
  over the live service); `add_root` is.

## Mutation checks (new tests fail without the fixes)

- `quit_sheet_for` old behaviour / tray "Sync now" label: 5 model tests failed (round 2).
- `what_text` (New,New) empty: `a_combined_record_never_has_an_empty_what` failed (round 2).
- `may_confirm` requiring only one tick (`||`): `an_unfamiliar_wow_folder_needs_both_ticks_…`,
  `a_switch_needs_ticks_and_says_local_files_are_archived` failed.
- Cross-variant refusal disabled: `a_switch_to_another_game_version_is_refused_plainly` failed (together with the
  previous mutation, 3 tests failed in that run).
- Head-bytes rotation check removed: `a_replacement_log_already_longer_than_the_old_one_is_still_read_from_its_start`
  failed.
- `quit_wait_text_with` ignoring the runtime text: `the_service_account_of_the_wait_wins_when_it_has_one` failed.
- All mutations were reverted; the final tests pass.
- Round 5: `keep_label` without "recommended" and "paused" text changed to "continues" each failed
  `card_pauses_recommends_keep_and_never_shows_a_path`; `Refresh` made interrupting failed
  `looking_things_up_never_interrupts_a_running_pass`. All reverted.

## Round 5 (F-2, F-3, Postponed)

- F-2: `source_card` model (no path, Keep recommended and primary, Push needs a second confirmation naming every
  computer, "settings sync is paused"); shown on Overview and in Computer and group while the runtime's
  `settings_source_pending()` is set (read every pass into `Shared.settings_source`); acts call `resolve_settings_source`.
- F-3: `interrupts_pass` still right alongside the runtime's quit-only `should_stop`: `interrupt.pending` cancels read
  scans, so lookups must not set it.
- `Explanation::Postponed` text comes from core; test shows it reads "next sync", not "not available".
- Not clicked live: the card needs runtime state that only a real folder change creates (native picker).

## Verify

Final results are in the reply (offline and native tiers, Windows).

## Decisions made

- Tail the log file instead of an in-memory ring: one source of truth; "Open log file" shows what the tab shows.
- Rotation: compare the first 64 bytes as well as the size (alternative: file id, not portable).
- Stable tray menu instead of rebuilding it (alternative: debounce rebuilds; still unsafe with a popup open).
- Quit starts immediately and the sheet only offers "Keep running" (alternative: wait for confirmation).
- WoW running blocks changing the WoW folder and switching group, not the Dropbox folder change.
- Inline confirmation card in the panel instead of a modal sheet (sheets block every other action).
- Guided consent in the card reuses the setup tick wording; ticks are sent as the identity/scope flags (never forced
  true); a switch always requires them because it enrolls; a familiar WoW folder needs none.
- Cross-variant refusal is decided in the app from the listed group's variant and again by the runtime.
- Hub log lines go to the app log through an app-side sink; the sink never calls the hub.
- Publishing counts keep pass-wide numbers and say so, rather than hiding them.

## Requests to runtime

- None open. (Earlier requests for real operations and log milestone lines were met.)

## Open issues

- Tray popup not driven; guided card and real switch not clicked in the app (native picker).
- Rotation: a replacement with identical first 64 bytes and longer than the old offset is read from the old position.
- `list_groups` may count a retired member (runtime limit, documented).
