# R12-app evidence (part 1: no runtime interface yet)

Branch `run012/R12-app` from main e176d75. Environment: Windows; offline and native verify tiers.

## Quit root cause (strong hypothesis, not reproduced live)

`refresh_tray` rebuilt the whole tray menu with fresh menu ids whenever the tray key changed, and the key
included the headline text, which changes with every progress step in a long pass. A menu replaced while its
popup is open drops the click, so no `tray: quit` line is written. Contributors: `tray_event` returned silently
without a tray; in setup mode `quit_sheet_for` gave no sheet and only the main view drew sheets; nothing logged
quit actions.

Fix: tray items are created once and updated in place; every tray click and quit step is logged; Quit starts the
quit at once and shows a live "Finishing: <step>" sheet (also in setup) with "Keep running"; a 1 s fallback opens
the sheet if a quit is still pending.

## Done

- Log tab (live, bounded 2000 lines, 1 MiB per poll, filter, Copy, Open log file, honours `WOWSYNC_LOG`).
- "Syncing…" instead of "Waiting"/"Sync now" while a pass runs (headline, tray, settings).
- Pure model for Computer and group (`computer_group.rs`) with tests; not yet wired.
- Version 0.4.1, `docs/release/v0.4.1.md`, required-cases section `R12-app`.
- Verify: `cargo xtask verify --tier offline` PASS, `--tier native` PASS (Windows).

## Not done (blocked on the R12-runtime interface, not on main yet)

Runtime progress detail in headline/tray/quit text; Computer and group panel, change WoW/Dropbox folder, group
switch; lab screenshots; user-doc updates for those.

## Decisions made

- Tail the log file instead of an in-memory ring: one source of truth, "Open log file" shows what the tab shows.
- Stable tray menu instead of rebuilding it (alternative: debounce rebuilds; still unsafe with a popup open).
- Quit starts immediately and the sheet only offers "Keep running" (alternative: wait for confirmation).
- WoW running blocks changing the WoW folder and switching group, not the Dropbox folder change.
- Old test `a_quit_during_setup_never_opens_a_sheet_that_setup_cannot_draw` kept by name with the new contract.
- `computer_group` carries `#[allow(dead_code)]` until wired.

## Requests to runtime

Progress fields (step, counts, names); quit-wait info; queries/operations for computer and group info, change
WoW folder, change provider folder with a "same group found?" preview, list groups, switch group; members with
last-seen times.

## Open issues

Rotation detection in the log tail can miss lines if the new file outgrows the old offset between polls.
No live screenshots yet.
