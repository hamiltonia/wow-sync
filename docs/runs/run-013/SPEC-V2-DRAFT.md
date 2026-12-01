# SPEC v2 draft: snapshot sync

Status: **draft for owner review** (D-35, 2026-12-01). It is not yet
authoritative. `SPEC.md` and `ACCEPTANCE.md` stay in force until the owner
approves this draft. Approval replaces the sections named below.

## Why

The owner (2026-12-01): "I expected something similar to the original, but
tracking a few versions of zips instead of just 1. This would give the
ability to handle conflicts, or a rollback if needed. It turned into this
convoluted 'review each addon' that isn't necessary. Assume the user is
setting up the system with the addons correctly."

The reference is the legacy `sync_wow.cmd` (two 7-Zip archives per game
version, plus a "who saved last" stamp). v2 keeps that model and adds what it
lacked:

- a short history of archives;
- links between add-ons and settings;
- conflict and rollback handling;
- a WoW-running check;
- a local backup before every apply;
- an automatic settings sync.

Performance and simplicity are primary goals.

## What changes in SPEC.md

| Section | Change |
|---|---|
| §1 Goals | G-01 to G-03 are reworded (below). G-04 to G-06 are unchanged. |
| §2 Vocabulary | Snapshot terms are added. "Master" and "Explicit push" are removed. "Recovery point" now means a snapshot. |
| R-01, R-02 | Unchanged. The whole WTF account folder is copied with its folder names as they are; nothing is copied between accounts or characters. |
| R-03 | Choosing a settings master is removed from setup. Retiring a computer is simplified (below). |
| R-04 to R-10 | **Replaced** by the new R-04 to R-10 below. |
| R-11 | Unchanged. |
| R-12 | Changed to report snapshots and computers (below). |
| R-13 | "One grouped summary per sync" now means one per applied snapshot. The rest is unchanged. |
| R-14 | Unchanged gates, plus the idle and snapshot performance rules below. |
| R-15, R-16 | Unchanged. R-16 also covers the move from v0.4 data (new R-10). |
| §4 Scenarios | Replaced (below). |
| §5 to §8 | Unchanged, except that references to masters, pushes and rejected releases are removed. |

### Goals (reworded)

| ID | Intent | Success looks like |
|---|---|---|
| G-01 | Follow the user across computers | Saved add-ons and changed settings reach every computer automatically when safe; each computer reports what it applied |
| G-02 | Keep it simple and understandable | One current snapshot per game version; the user can always see who saved it, when, and what each computer has |
| G-03 | Preserve recoverability | A short, configurable history plus a local backup make every sync undoable; conflicts never lose a copy |

### Vocabulary (added)

- **Add-ons snapshot:** one archive of a computer's `Interface\AddOns`
  folder for one game version, created by **Save add-ons**.
- **Settings snapshot:** one archive of the game version's `WTF\Account`
  folder. Every settings snapshot records the add-ons snapshot it was taken
  with (its **link**) and the settings snapshot it started from (its
  **parent**).
- **Current:** the newest snapshot of each kind in the group, which every
  computer converges to.
- **Base:** for each kind, the snapshot this computer last applied or
  published. Local change detection compares against the base.
- **Local backup:** a copy, kept on this computer, of what an apply is about
  to replace.

## New requirements (replace R-04 to R-10)

### R-04: What is synced

- Per game version (variant) and group, two things are synced:
  - **Add-ons:** the whole `Interface\AddOns` folder. Folders that are
    added, changed or removed follow the snapshot exactly, as with
    `robocopy /MIR`. The app does not judge versions, `.toc` metadata or
    compatibility (D-21: a sync tool, not add-on police).
  - **Settings:** the `WTF\Account` folder, mirrored the same way.
    - Excluded: `*.bak` and `*.old` files, and WoW's own server-synced cache
      files (`config-cache.wtf`, `bindings-cache.wtf`, `macros-cache.txt`)
      under the account folders.
    - `WTF\Config.wtf` (per-machine graphics) is not synced.
- No scan of individual add-ons, no ownership analysis of saved variables,
  and no per-add-on decisions.
- The user is responsible for setting up the add-ons correctly. The app
  copies what is there.

### R-05: Saving add-ons (manual)

- **Save add-ons** is a button on every computer, in the window and in the
  tray.
- It creates one add-ons snapshot and one settings snapshot linked to it.
  Both become current for the group.
- The app never saves add-ons automatically. If this computer's add-ons
  differ from its base, the app shows "Add-ons changed here — not saved"
  with the button. It does not publish them.
- If two computers save close together, the newest completed save is
  current. The other one stays in history and the user is told.

### R-06: Settings sync (automatic)

- After WoW closes (a finished play session), and at start, the app checks
  quietly whether `WTF\Account` differs from its base. If it does, it
  publishes a new settings snapshot. The new snapshot is linked to the
  add-ons snapshot this computer currently has, and its parent is the base.
- Another computer applies a newer current settings snapshot automatically
  when all of these hold:
  - WoW is not running;
  - its own settings have not changed since its base;
  - the snapshot's linked add-ons snapshot is applied there, or is applied
    first as part of the same operation.
- Settings are never merged.

### R-07: Linking add-ons and settings

- A computer never ends with settings applied over add-ons other than the
  linked ones. Applying a settings snapshot whose link differs from the
  installed add-ons first applies the linked add-ons snapshot, then the
  settings, as one operation.
- Pruning never removes an add-ons snapshot that a retained settings
  snapshot links to (see R-09).

### R-08: Conflicts

- **Settings conflict:** both this computer and the group have new settings
  since the common base. This computer's copy is still published as a
  snapshot, so both are in history. The app then asks which to keep, with
  the newer one preselected. Nothing is applied until the user chooses.
  Other game versions continue.
- **Unsaved add-ons:** a new add-ons snapshot arrives while this computer
  has unsaved add-on changes. The app asks before replacing them:
  - **Use the shared add-ons:** the local copy goes to the local backup.
  - **Save mine instead:** this computer's add-ons become current.
- **A save replaces unshared settings:** when a new add-ons snapshot
  arrives with its linked settings, this computer's unpublished settings
  are first published as a snapshot linked to the old add-ons. The save
  then wins, and the user is told how to restore the older settings.

### R-09: History, retention and rollback

- Each group keeps the newest **3 add-ons snapshots** and **5 settings
  snapshots** per game version by default. Both numbers can be changed in
  Settings, with a minimum of 1.
- Pruning skips any add-ons snapshot linked from a retained settings
  snapshot, and any snapshot involved in an unresolved conflict. The extra
  copies are listed as temporary exceptions.
- **Restore:** History lists the snapshots (kind, computer, time, size,
  link). Restoring a settings snapshot publishes it, with its linked
  add-ons, as the new current state for all computers. Offline computers
  follow the restored state when they return, because it is newer.
- Restoring is itself recorded and can be undone.
- Each computer keeps a local backup of the last **2** replaced states, add-ons
  and settings, with an **Undo last sync on this computer** action.

### R-10: Storage, integrity and moving from v0.4

- **Few, large files:** each snapshot is one compressed archive plus at
  most one small description file, and each computer has one status file.
  There are no per-file objects.
- **Atomic publishing:** an archive is written under a temporary name and
  renamed when complete. Its description, written last, records its size and
  hash.
- **Verified apply:** a computer applies only a complete archive whose hash
  matches. It extracts to a staging folder first and swaps folders in only
  when extraction succeeded. A partially delivered archive is "waiting for
  Dropbox", never applied.
- **Moving from v0.4.x:** an upgrading computer keeps its group, variant and
  name without re-running setup.
  - v0.4 per-file data in Dropbox is left untouched. The user can remove it
    later with an explicit button, never automatically (R-16).
  - Until the group has a first add-ons snapshot, every computer shows
    "No snapshot yet — press Save add-ons on the computer whose add-ons are
    right". Nothing is applied until someone saves.

### R-03 simplification: computers

- There is no settings master; any computer can save.
- **Remove computer** (GUI) hides a retired computer from "waiting for"
  lists while keeping its history. Its status file is kept but ignored
  until it re-enrolls.

### R-12 replacement: status

- **The headline shows this computer's state:**
  - "Up to date with <snapshot from COMPUTER, time>";
  - "Syncing: <what>", shown only while an actual change is being saved or
    applied;
  - "Waiting for WoW to close";
  - "Waiting for Dropbox to finish downloading";
  - "Needs your choice";
  - "Error".
- Quiet background checks never change the headline or tray.
- The **Computers** list shows each computer's applied add-ons and settings
  snapshots and when it last reported. It never calls a stale report current.
- **Activity** lists saves, applies, conflicts, restores and backups, with
  the computer and the time.
- The **Log** stays as it is in v0.4.1.

### R-14 additions: performance

- **Idle check:** default every 60 s, plus file-watch events where
  available. It compares sizes and modification times against the base
  record and uses no hashing when nothing changed.
- **Targets to measure in run-013 and approve before they become gates,**
  on the owner-size lab (≈3.3 GB add-ons):
  - Save add-ons time and archive size;
  - settings publish time;
  - apply time;
  - idle CPU.
- The 100 MiB memory limit and the 10 s reaction limit still hold during
  idle. Archiving and extraction stream data and do not hold archives in
  memory.

## Scenarios (replace §4)

1. The desktop updates add-ons in CurseForge and presses **Save add-ons**.
   The laptop applies the add-ons and the linked settings when WoW is closed
   there. Both computers show the same current snapshot.
2. The user plays on the laptop and closes WoW. Its settings publish
   automatically, and the desktop applies them when idle.
3. Both computers played offline. The second one to sync sees a settings
   conflict, keeps both copies in history and asks which one to keep.
4. A save breaks something. The user restores yesterday's snapshot from
   History. Every computer, including one that was offline, ends on the
   restored add-ons and their linked settings.
5. The laptop updated add-ons but forgot to save, and a desktop save
   arrives. The laptop asks before replacing its add-ons.
6. WoW is running on the laptop. Nothing is applied there until it closes.
7. Dropbox has only half-delivered an archive. The laptop waits and applies
   it once the archive is complete and its hash matches.
8. A computer upgrades from v0.4.1. It keeps its group, shows "No snapshot
   yet" until the first save, and leaves the v0.4 data alone.

## ACCEPTANCE.md changes

| IDs | Change |
|---|---|
| A-01 to A-05, A-21 to A-24, A-26 to A-47 (not A-25) | Kept, re-pointed to v2 requirement IDs. Wording about masters, pushes and rejections is removed. |
| A-06, A-10 | Replaced: save add-ons, apply on others, add and remove folders mirrored, restore from history. |
| A-07, A-08, A-09, A-48 | **Retired:** no per-add-on ordering or `.toc` comparison. |
| A-11 to A-15 | Replaced: automatic settings publishing after a session, apply when unchanged, settings conflict with both copies kept, unsaved add-ons prompt. |
| A-16, A-17 | Replaced: configurable retention 3/5, link-protected pruning, temporary exceptions. |
| A-18, A-19 | Replaced: restore publishes a new current state, and offline peers follow it. |
| A-20 | Kept: delayed, partial or duplicate archive delivery across three replicas. |
| A-25 | Replaced by the Activity and History checks. |
| New | Upgrade from v0.4.1 keeps the group; quiet idle checks never flip the tray; the snapshot performance measurements. |

Ids are kept stable: retired ids stay listed as retired, and new ids
continue from A-49.
