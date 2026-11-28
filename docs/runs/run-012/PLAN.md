# Run 012 plan (proposed): see what it's doing, quit promptly, settings after setup

Status: **proposed, not approved.** No worker may start until the owner
approves this plan (an owner decision row in
[OWNER-DECISIONS.md](../../OWNER-DECISIONS.md)). The owner has said usage is
unlimited; usage would be tracked in `USAGE.md`. Target: the `v0.4.1`
Windows pre-release.

## Why: owner report, 2026-11-28 (RYZENFISH, v0.4.0)

> "it's not quick, it's running now I can't tell what it's doing. I think it
> would be nice to have a visible log file in the app … I also don't see any
> way to change settings after initial setup, e.g. wow, dropbox dirs, the
> sync group I'm in, what sync groups exist … when I tell it to quit, it
> doesn't quit, also can't tell why. It sits on the 'waiting' screen and says
> sync now, but I don't know what it's doing."

Orchestrator diagnosis from the owner's log
(`wowsync-RYZENFISH-20261128-122130.log`, read-only):

- **Slow first pass.** It took 210 s. Reading was fast: 103,522 files were
  reused from the hash cache and 4,934 were read again.
- **Publishing took 184 s for 271 KB.** `RealEffects::stat_object`
  (`crates/wow-sync-runtime/src/effects.rs` ~473) calls
  `ProviderRoot::check_object`, which reads and hashes the whole existing
  Dropbox copy of every file it publishes, even when the copy is already
  there. Every publish rereads tens of thousands of Dropbox files (design
  note Q-7, "re-hashed on every publish", was never revisited).
- **No progress during that time.** The log shows only `phase: publishing`.
  One log line is malformed: `published 36 add-ons (from this computer): ,
  files …`, with an empty name list.
- **Quit.** Tray Quit leads to `begin_quit` and then `Cmd::QuitWhenSafe`,
  which waits for the running write step to finish. Publishing counts as
  one step, so Quit can wait minutes. Nothing on screen says why, and the
  log records nothing for Quit.
- **No settings after setup.** There is no way to change the WoW folder, the
  provider (Dropbox) folder or the group after setup, or to see which
  groups exist.

## Goals

1. **Fast publishing (performance).**
   - Do not reread an object that already exists in the provider folder.
     Objects are named by their content hash and written only if absent,
     and readers check hashes when they apply. Trust a present object whose
     size matches, or keep a provider hash cache keyed by size and mtime
     (as for AddOns). Workers propose which, and the reviewer checks it is
     safe.
   - Publish only folders whose tree changed since this computer's last
     state, not every eligible folder.
   - Target: a pass with no changes and one with a single small change
     each publish in seconds on the owner-size lab (102 folders, about
     3.3 GB).
2. **Show what it's doing.**
   - The headline and tray show the current step with counts and a name:
     "Checking add-ons: 1,200 of 35,000", "Uploading BagBrother: 20 files",
     "Installing Hide Anything from LENOVOFISH".
   - "Waiting" and "Sync now" never appear while a pass is running.
   - Fix the malformed "published N add-ons: ," log line.
3. **Activity log in the app.**
   - A **Log** page (or a section of Activity) that shows the diagnostic
     log live and in plain words, scrolled to the newest lines, with filter
     by level, **Copy**, and **Open log file**.
   - It shows the same privacy-filtered lines as the file: no account or
     character names, no absolute paths.
4. **Quit that explains itself.**
   - Quit starts within 2 s. Publishing and other long write steps check
     for quit between objects, not only between steps. They stop at a safe
     point and resume next start (publishing already resumes).
   - If a step must finish first (an install in progress), the quit sheet
     says what it is waiting for and shows progress, with "Keep running".
   - Log quit requested, waiting for (step), and quit.
5. **Settings after setup.** A **Computer and group** section in Settings:
   - shows the WoW folder, client variant, provider folder, group name and
     id, this computer's name, and the other members with their last seen
     time;
   - **Change WoW folder:** guided like setup, including install identity
     and safe-scope validation. The same variant keeps the group; a
     different variant must join or create a group for that variant
     (SPEC rules on variant boundaries).
   - **Change provider folder:** for example after moving Dropbox. Find the
     existing group in the new folder and check that it is the same group
     id; never silently create a new group.
   - **Groups:** list the groups found in the provider folder (name,
     variant, members). Switching group means leaving the current group and
     doing guided enrollment into the other one. Re-enrollment follows the
     SPEC retirement rules.
   - Nothing changes until the user confirms. Every change is in Activity
     and the log.

**Not in this run:** the Dropbox storage redesign (fewer, compressed
archives and batched cleanup), which the owner asked about on 2026-11-28.
It gets its own plan afterwards because it changes the storage format and
needs an existing-group migration.

## Owner decisions needed (the plan's defaults)

| # | Question | Default |
|---|---|---|
| Q12-1 | Trust a present, size-matching content-addressed object without rereading it? | Yes, with a provider hash cache keyed by size and mtime as a second check; readers still verify on apply |
| Q12-2 | Can switching groups be done in the app, or only by showing the groups and how to re-run setup? | In the app, as leave plus guided enrollment, with confirmation |
| Q12-3 | Log page location | A tab inside Activity: "Changes" or "Log" |
| Q12-4 | Release without asking again when all gates pass? | Yes, `v0.4.1` pre-release |

## Packets

| ID | Role / model | Owns |
|---|---|---|
| R12-runtime | implementation / claude-sonnet-5.5 | goals 1, 2 (progress events, log line), 4 (quit points), 5 (runtime and adapter operations for changing folders and the group) |
| R12-app | implementation / claude-sonnet-5.5 | goals 2–5 UI, version 0.4.1, release notes |
| R12-review | review / claude-opus-5.5 | safety of goal 1 (object trust) and goal 5 (enrollment boundaries) |
| R12-check | verification / gpt-6.1-sol | dispatch artifact on synthetic labs |

## Gates for `v0.4.1`

- Both verify tiers pass; CI is green, including macOS `verify-offline`.
- The release dispatch build succeeds.
- R12-check reports PASS on the dispatch artifact for:
  - publish time on the owner-size lab: no-change and one-change passes,
    before and after;
  - progress text shown throughout a long first publish;
  - Quit during publishing finishes within 2 s, and the next start resumes
    with nothing lost and no partial state record;
  - the Log page is live and privacy-filtered;
  - changing the WoW folder (same and different variant), changing the
    provider folder (same group found, and wrong or missing group refused),
    and switching groups with confirmation;
  - no writes outside the lab;
  - memory ≤ 100 MiB with the window hidden;
  - all v0.4.0 regression items.

## Data boundaries

The usual run rules apply. Never touch the real WoW install, `D:\Dropbox`,
`D:\WoWSyncDemo`, the owner's state or running process. Every candidate
launch passes `--dev --install --state --provider`.
