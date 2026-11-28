# R12-app evidence

Branch `run012/R12-app` (from main e176d75, merged with main 1bac2e5). Environment: Windows 11, debug build,
lab under `D:\WoWSyncLab\R12-app\` (synthetic `_forever_` install, lab provider and state; every launch used
`--dev --install --state --provider` and `WOWSYNC_LOG` in the lab).

## Quit root cause

Strong hypothesis, **not reproduced live on the old build** (no e176d75 build was made): `refresh_tray` rebuilt
the whole tray menu with fresh menu ids whenever the tray key changed, and the key included the headline text,
which changes with every progress step of a long pass. A menu replaced while its popup is open drops the click, so
no `tray: quit` line is written. Contributors: `tray_event` returned silently without a tray; in setup mode
`quit_sheet_for` gave no sheet and only the main view drew sheets; quit actions were not logged.

Fix: tray items are created once and updated in place; every tray click and quit step is logged; Quit begins at
once and shows a live "Finishing: <step>" sheet (also in setup) with "Keep running"; a 1 s fallback opens the
sheet if a quit is still pending; the runtime hub's `request_quit`/`quit_ready`/`quit_wait` supply the step text.

Live confirmation on the new build (Ctrl+Q, a tray popup cannot be driven with UI Automation): during a 5.5 GB
"Publishing BigFour: 43 of 1,465 files" pass, `app.log` shows `act Quit`, `quit requested (quit chosen)`,
`quit: waiting, Finishing: Publishing BigFour: 43 of 1,465 files, 156.0 MB of 5.5 GB…`, `quit: safe to stop,
exiting` and the process exited within the same second. The "still waiting" sheet was therefore not seen on
screen (the publish stops at once); it is covered by model tests. The tray popup itself was not exercised.

## Done

- Progress text (all from `progress_ui::text`, so headline, Overview, tray tooltip and quit sheet agree):
  "Checking files: N of N", "Working out what to update", "Publishing BigTwo: 167 of 661 files, 494.0 MB of
  2.4 GB". Lab: `publishing-progress.png`. Never "Waiting"/"Sync now" while a pass runs ("Syncing…", button
  disabled).
- Quit-wait text from the runtime hub (`live_quit_text`), model fallback when the hub has none.
- Log tab: `log-tab-during-publish.png`.
- Computer and group panel wired to the runtime interface (info, groups, check WoW / Dropbox folder, change WoW,
  change Dropbox, switch group; inline confirmation card; success/failure notice; WoW running blocks WoW-folder
  change and switch). Refreshed when App settings opens.
- `history_ui::what_text` for combined records: "several add-ons" / "several add-ons removed" (was empty).
- Version 0.4.1, `docs/release/v0.4.1.md`, required-cases section `R12-app`.

## Computer and group: what was and was not verified

The runtime bodies were still "not available yet" on main 1bac2e5. In the lab the panel shows "This computer's
setup could not be read: not available yet" plainly and logs a WARN (`computer-and-group-not-available-yet.png`).
**The real change/confirm/switch flows were not exercised live**; only the pure mapping, confirmations and
blocking are tested (`computer_group::tests`). Re-check once the runtime bodies land.

## Mutation checks (new tests fail without the fixes)

- `quit_sheet_for` reverted to the old behaviour and tray sync label to "Sync now": 5 model tests failed
  (`a_quit_during_setup_never_opens_a_sheet_that_setup_cannot_draw`, `a_quit_in_setup_or_while_syncing_always_explains_itself`,
  `a_running_pass_never_reads_waiting_or_offers_sync_now`, `quit_sheet_only_while_applying`,
  `the_quit_sheet_names_the_step_being_finished`).
- `what_text` (New,New) returning an empty string: `a_combined_record_never_has_an_empty_what` failed.
- Computer and group / quit-wait wiring tests were not mutated (new pure functions, no prior behaviour).

## Verify

Final results are in the reply (offline and native tiers, Windows).

## Decisions made

- Tail the log file instead of an in-memory ring: one source of truth; "Open log file" shows what the tab shows.
- Stable tray menu instead of rebuilding it (alternative: debounce rebuilds; still unsafe with a popup open).
- Quit starts immediately and the sheet only offers "Keep running" (alternative: wait for confirmation).
- WoW running blocks changing the WoW folder and switching group, not the Dropbox folder change.
- Inline confirmation card in the panel instead of a modal sheet (sheets block every other action).
- Confirming the card sets identity and scope confirmation on WoW-folder change and group switch, because the
  card states the folder/group; for an unfamiliar client this is weaker than guided enrollment (see open issues).
- A switch first runs `check_wow_folder` on the current folder to obtain the digest the switch needs.
- Old test `a_quit_during_setup_never_opens_a_sheet_that_setup_cannot_draw` kept by name with the new contract.

## Requests to runtime

- Real bodies for `computer_info`, `list_groups`, `check_wow_folder`, `change_wow_folder`,
  `check_provider_folder`, `change_provider_folder`, `switch_group`.
- Log lines at progress milestones during a long publish: `app.log` shows nothing between `phase: publishing`
  and `published …` (the hub's quit lines did not appear in the app log either).
- Confirm that a switch needs no extra guided enrollment beyond the flags and digest the app sends.

## Open issues

- Log-tail rotation detection can miss lines if the new file outgrows the old offset between polls.
- Unfamiliar-client (`needs_guided_confirmation`) confirmation is the single card, not guided enrollment.
- The Overview shows per-add-on counts for the whole add-on set ("1,063 files") when one add-on publishes;
  a runtime figure, not checked further.
- No old-build repro; tray popup not driven.
