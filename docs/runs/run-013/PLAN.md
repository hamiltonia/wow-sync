# Run 013 plan (proposed): snapshot sync (v2)

Status: **proposed, waiting for owner approval.** No worker starts before
approval of this plan, of [SPEC-V2-DRAFT.md](SPEC-V2-DRAFT.md) and of a
credit ceiling. Target: the `v0.5.0` Windows pre-release.

## Why

The owner (2026-12-01) rejected the per-add-on model as over-complicated and
asked for an approach close to the legacy batch files: a few versions of
zips, conflicts, rollback, performance and simplicity. D-35 records his
answers:

1. Use snapshots, not per-add-on review. **Save add-ons** is a manual
   button; automatic sync covers WTF settings only.
2. Add-ons and settings stay separate but linked, so settings never land
   over the wrong add-ons.
3. Retention is configurable, with 3 add-ons and 5 settings snapshots by
   default.
4. **Save add-ons** is available on every computer.
5. Refactor, not rewrite: keep the app window, tray, setup, adapters,
   updater, CI and release. Replace the sync engine.

## What is kept and what is replaced

| Kept | Replaced or deleted |
|---|---|
| `wow-sync-adapters` (safe writes, WoW-running detection, scanning, the updater, local state) | `wow-sync-core` (29k lines): the ledger, per-add-on targets, settings authority and removal rules. Variant, install-detection and group-enrollment code moves to the new engine or to the adapters first. |
| `wow-sync-app` shell (tray, window, setup, Settings, Log, Quit) | `wow-sync-runtime` (28k lines): the per-file service, settings cycle and decisions |
| CI, `cargo xtask verify`, release workflow, docs and evidence rules | `wow-sync-proto` (7k lines): an old prototype |
| | The per-add-on pages (conflict, release choice, settings exceptions, pushes, pause) |

New: a `wow-sync-snap` crate, the snapshot engine. Its estimated size is
3–5k lines plus tests. It has no GUI dependency and is testable offline
(A-43).

## Packets

| ID | Role / model | Owns | Starts after |
|---|---|---|---|
| R13-spike | implementation / claude-sonnet-5.5 | Measure the archive format on a copy of the owner-size lab (≈3.3 GB add-ons, plus WTF). Compare zip-deflate, zip-zstd and tar.zst on create time, extract time, size and peak memory, with streaming. Recommend one. No product code. | approval |
| R13-engine | implementation / claude-sonnet-5.5 | `wow-sync-snap`: Dropbox layout; snapshot create, atomic publish and verify; staging extract and folder swap; base records; quiet size/mtime change detection; linking; conflict detection; retention with link protection; restore; local backup and undo; status files; reading the v0.4 group and enrollment for the upgrade. Offline tests for every SPEC v2 scenario. | spike |
| R13-app | implementation / claude-sonnet-5.5 | Rewire the app to the engine: headline and tray rules (quiet checks never flip), Save add-ons, History and Restore, conflict and unsaved-add-ons prompts, Computers, retention settings, Undo last sync, "No snapshot yet". Delete the core, runtime and proto crates and the old pages. Version 0.5.0 and release notes. | engine API merged |
| R13-review | review / claude-opus-5.5 | Data safety: apply and swap atomicity, pruning versus links, conflict and no-loss rules, the WoW-running check at the swap, the upgrade path, and no writes outside authorised folders. | engine and app |
| R13-check | verification / gpt-6.1-sol | Release-dispatch artifact on synthetic labs: SPEC v2 scenarios 1–8, performance measurements, memory, the tray not flipping when idle, upgrade from v0.4.1, no writes outside the lab. | review fixes merged |

Limits:

- at most 3 concurrent workers and 12 worker launches in total;
- no nested workers;
- 2 retries per task before escalating to the owner.

The orchestrator updates `SPEC.md` and `ACCEPTANCE.md` from the approved
draft before R13-engine starts.

## Gates for `v0.5.0`

- Both verify tiers pass; CI is green, including macOS `verify-offline`.
- The release dispatch build succeeds.
- R13-review has no open major findings.
- R13-check reports PASS for:
  - scenarios 1–8 on the dispatch artifact, including both conflict
    prompts, a restore followed by an offline peer, and a half-delivered
    archive;
  - measured times and sizes for Save add-ons, settings publish and apply
    on the owner-size lab, reported against v0.4.1;
  - memory ≤ 100 MiB with the window hidden, and idle CPU reported;
  - the tray and headline staying unchanged across 10 minutes of idle
    checks;
  - Dropbox file count bounded by retention: at most (3 add-ons + 5
    settings) × game versions, plus descriptions and one status file per
    computer;
  - an upgrade from a v0.4.1 lab state keeping its group, with the v0.4
    data left untouched;
  - no writes outside the lab.

## Owner decisions (plan defaults)

| # | Question | Default |
|---|---|---|
| Q13-1 | What does the settings sync exclude? | `*.bak` and `*.old`, WoW's server-synced cache files, and `WTF\Config.wtf` |
| Q13-2 | How often does the quiet idle check run? | Every 60 s, plus file-watch events and WoW closing |
| Q13-3 | How many local backups on each computer? | The last 2 replaced states |
| Q13-4 | Archive format | Chosen by the orchestrator from R13-spike measurements, recorded for review |
| Q13-5 | Release without asking again when all gates pass? | Yes, as a `v0.5.0` pre-release |
| Q13-6 | Credit ceiling | **15,000 AIU** for run-013, with no new work started at ≥ 14,000. Run-012 used 5,274 AIU; this run replaces the engine. |

## Data boundaries

The usual run rules apply. Never touch the real WoW install, `D:\Dropbox`
(except reading the owner's logs), `D:\WoWSyncDemo`, the owner's state or
his running app. Every candidate launch passes
`--dev --install --state --provider` into `D:\WoWSyncLab\R13-*`. The
owner-size lab is copied, never modified in place.

## Owner storage note

On the owner-size lab, each add-ons snapshot is roughly a compressed copy
of about 3.3 GB. R13-spike measures the real size. With 3 retained
snapshots, Dropbox may hold a few GB per game version. This is the same
trade-off the batch files made, with more history. Lowering the retention
number reduces it.
