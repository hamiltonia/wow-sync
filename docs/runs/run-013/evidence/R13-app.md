# R13-app evidence

Branch `run013/R13-app` (from main bd83853). `cargo xtask verify --tier offline` PASS and
`--tier native` PASS (Windows, debug build). Retired cases: see `tests/RETIRED-CASES.md`
(140 whole cases retired, 19 trimmed, 46 kept; 3 new `R13-app` cases added).

## What was built
`wow-sync-app` now runs on `wow-sync-snap`. `wow-sync-core`, `wow-sync-runtime`,
`wow-sync-proto` and the old per-add-on pages are deleted. Pages: Overview, History,
Computers, Log, Settings, About, setup. Versions are 0.5.0; release notes in
`docs/release/v0.5.0.md`. xtask, CI and deny.toml references fixed.

## GUI walk (labs under `D:\WoWSyncLab\R13-app\`, always `--dev --install --state --provider`)
- **Scenario 1**: both computers start on "No snapshot yet — press Save add-ons on the
  computer whose add-ons are right". Save opens a confirm sheet; after confirming, A reads
  "Up to date" ("Saved 2 add-on folders…"). B applies about 2 s later ("Applied add-ons
  snapshot 0353 from LabA") and reads "Up to date".
- **Scenario 2**: a settings edit on B published ("Shared settings: 1 file → snapshot
  71db"); A applied it on its next 60 s poll.
- **Scenario 3**: different offline settings edits on both. B showed amber "Needs your
  choice" with "Two computers changed the settings — Settings are never mixed. Pick the one
  to keep; the other stays in History." The newer copy is preselected. "Apply this choice"
  published, A followed.
- **Scenario 8**: a fabricated v0.4 install migrated into group "Upgrade group", add-ons
  untouched. Settings → "Remove old v0.4 data from Dropbox…": Cancel kept it; confirm
  removed `WoWSync` from the lab Dropbox and left the add-ons intact.
- Also walked: add-on change detected on A ("Add-ons changed here — not saved", after the
  poll) → Save → B applied; **Undo last sync** on B (sheet, confirm, Delta add-on removed,
  history shows "The last sync was undone"); **Restore** on a non-current History entry (Restore
  is hidden on the current entry), and restoring the previous entry again as the undo (add-ons
  come back with it); **Computers** page with **Remove computer** confirm (cancelled, kept A);
  **Settings** retention steppers (add-ons held at minimum 1), group list, start-with-Windows.
- **10-minute idle**: A and B left idle, window open, 10 minutes. Zero new log lines (no tray
  or headline change), both stayed "Up to date". Working set 85 MB (A) and 86 MB (B) flat,
  debug build, under the 100 MiB budget.
- **Owner-size save (OD-3)**: copied the real `_forever_` AddOns and WTF\Account read-only
  with robocopy /E (35,852 files, 3.5 GB) into lab OA. First Save took about 6 minutes in a
  debug build, snapshot 3.2 GB. The engine reported neither activity nor progress counts
  during the long file-reading stretch (working set peaked at 101 MB in the debug build).
  Because of that the window showed the amber "No snapshot yet" headline for the whole
  time, which was wrong. Fix made: a save in flight counts as real work in the app
  (`overlay_saving`), so headline and tray read "Syncing… saving to Dropbox" and the card
  says "Saving add-ons: reading every add-on file. The first save of a large set takes
  several minutes." Verified by the tray log (Syncing → Up to date) on a small lab; the
  6-minute run was not repeated after the fix. A numeric progress bar is wired but did not
  appear because the engine emitted no progress during this stage. Release-build speed not
  measured.

## Decisions
- Save in flight is shown by an app-side overlay rather than changing the wow-sync-snap API
  (alternative: report a gap in the engine; engine progress during file reading would be
  the better long-term fix).
- Restore hidden on the current entry (the engine rejects it) rather than showing the error.
- Undo restore is the Restore of the previous entry; no separate button.
- Dev-mode enrolment joins the first group in the provider else creates "My add-ons".
- Required cases retired in bulk with a script; list and reasons in `tests/RETIRED-CASES.md`.

## Not done / open
- Engine gives no progress counts during the initial file scan (above). Suggest R13-engine
  follow-up.
- Computers page: the own computer showed "Not heard from yet".
- Notification toggles / `OsNotifier` and diagnostics export were dropped with the old
  crates; old pause, master and exception pages removed as the packet specifies.
- "Switch to group" and "Start a new group" not exercised in the GUI. macOS untested.
- Prose mentions of deleted crates remain in `docs/ARCHITECTURE.md` and
  `docs/REPO-MAP.md` (only links were fixed).
- Cosmetic: some buttons stretch full width inside cards.
- Lab launch race: starting two fresh computers at the same instant created two groups
  ("My add-ons", "My add-ons 2"); launched sequentially thereafter.
- Measurements are debug builds.
