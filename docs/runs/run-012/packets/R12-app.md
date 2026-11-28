# R12-app: show what it's doing, log tab, quit, Computer and group settings

Role: implementation, claude-sonnet-5.5. Read [COMMON.md](COMMON.md) and
[../PLAN.md](../PLAN.md).

- **You own:** `wow-sync-app`, the version bump to 0.4.1,
  `docs/release/v0.4.1.md` and user docs.
- **Do not edit runtime, core or adapters.** Ask the orchestrator in your
  reply, and R12-runtime provides it.
- R12-runtime commits an interface first: progress fields, quit-wait info
  and folder or group operations. Until the orchestrator tells you it is on
  `main`, build what does not depend on it (goals 3 and 4 app side, layout
  for 5). Then merge `main` into your branch.

## Owner report to fix (2026-11-28, v0.4.0)

> "I can't tell what it's doing … nice to have a visible log file in the
> app … no way to change settings after initial setup, e.g. wow, dropbox
> dirs, the sync group I'm in, what sync groups exist … when I tell it to
> quit, it doesn't quit, also can't tell why. It sits on the 'waiting'
> screen and says sync now, but I don't know what it's doing."

The owner's log shows a 3-minute "publishing" phase with no progress. It
also shows **no log line at all for the Quit attempt**, so investigate the
tray Quit path first:

- `TrayEv::Menu` with the quit id;
- `request_quit` → `Sheet::Quit`, and whether that sheet is shown when the
  window was hidden or on the setup or other pages;
- `begin_quit` → `QuitWhenSafe` (`app.rs` ~944, ~1036, ~1355; `backend.rs`
  ~1142).

Find why Quit appeared to do nothing, fix it, and test it.

## Build

1. **Show what it's doing.**
   - While a pass runs, the headline, the Overview "status" area and the
     tray tooltip show the current step from R12-runtime's progress, in
     plain words with counts, for example:
     - "Checking add-ons: 1,200 of 35,000";
     - "Uploading BagBrother (from this computer): 20 of 64 files";
     - "Installing Hide Anything from LENOVOFISH".
   - Never show "Waiting" or offer "Sync now" while a pass is running.
     "Sync now" is disabled or reads "Syncing…".
2. **Log tab in Activity (D-34 Q12-3).**
   - Activity gets tabs: "Changes" (the existing view) and "Log".
   - Log shows the diagnostic log live: the newest lines at the bottom, and
     it stays scrolled to the bottom unless the user scrolls up.
   - Filters: All, Warnings and errors.
   - Buttons: **Copy** (the visible lines) and **Open log file**, which
     opens the folder with the file selected.
   - Read from the same file the app writes (respect `WOWSYNC_LOG`), or
     from an in-memory ring kept by the logger. Pick one and justify it.
   - Bound the memory: for example the last 2,000 lines, checked under the
     100 MiB hidden budget. Read only new bytes, never the whole file each
     tick.
   - Keyboard and screen-reader access as on other pages. Lines are
     already privacy-filtered by the logger; do not add names or paths.
3. **Quit that explains itself.**
   - Tray Quit and window Quit always do something visible within 1 s:
     either the app exits, or a sheet shows "Finishing <step> — <progress>
     — WoW Sync will close when it's safe" with "Keep running".
   - The sheet must be visible even when the window was hidden: show the
     window first.
   - Log every quit action.
4. **Computer and group in Settings (D-34 Q12-2).** Using R12-runtime's
   operations:
   - Show the WoW folder, variant, Dropbox (provider) folder, group,
     this computer's name and the members with their last-seen times.
   - **Change WoW folder…** reuses the setup install picker and its
     checks, then asks for confirmation.
   - **Change Dropbox folder…** opens a folder picker. It shows whether the
     same group was found, then asks for confirmation. If the group isn't
     there, say so plainly.
   - **Groups in this Dropbox folder** is a list. **Switch to this group…**
     shows a confirmation that says exactly what happens: this computer
     leaves <group>, its history is kept, and it then goes through setup
     for <group>. Guided enrollment follows.
   - Every action asks for confirmation, is blocked with a plain reason
     while WoW is running if a game-file change would follow, and shows a
     result notice.
5. **Fix any other stale text you find** that says "Waiting" while work is
   happening.

## Done when

- Every item above works in the GUI on R12-runtime's merged code and is
  tested where it is model logic (`model.rs`-style unit tests).
- A screenshot set in evidence, on a lab install with the dev flags:
  - progress during a long publish;
  - the Log tab;
  - the quit sheet waiting during a publish, then the app exiting;
  - each Computer and group screen and its confirmations.
- The release notes for `v0.4.1` say in plain words what changed and how to
  use the new settings.
