# WoW Sync: intent specification seed

Status: specification approved by the owner at `7a2ccdf` on 2026-11-14.
Runs 001 to 007 are closed. Run-005 closed run-004's gaps (uninstall
recovery of code and settings, the 32 MiB settings cap, Q-88, DataAtRisk) and
published the `v0.1.0` Windows
[pre-release](https://github.com/hamiltonia/wow-sync/releases/tag/v0.1.0),
which only worked on synthetic, marker-gated data. Run-006 published the
`v0.2.0` [pre-release](https://github.com/hamiltonia/wow-sync/releases/tag/v0.2.0):
real installs work without an opt-in marker (the marker now only matters in
the optional test mode). Back up your `Interface\AddOns` and
`WTF` folders first; that is advice, not a gate. Run-006 report:
[docs/runs/run-006/REPORT.md](docs/runs/run-006/REPORT.md). Current state and
open owner questions:
[docs/runs/run-006/HANDOFF.md](docs/runs/run-006/HANDOFF.md).
Decisions: [docs/OWNER-DECISIONS.md](docs/OWNER-DECISIONS.md).
Run-007 (D-29) published the `v0.3.0`
[pre-release](https://github.com/hamiltonia/wow-sync/releases/tag/v0.3.0)
([notes](docs/release/v0.3.0.md); download
`wow-sync-0.3.0-windows-x64.zip`). It adds:
- finding WoW on any drive, with a folder picker when it cannot be found;
- reading large `.toc` files;
- syncing add-ons that cannot be recognised, using published lineage;
- a diagnostic log on by default, at
  `%LOCALAPPDATA%\WoWSync\state\logs\wow-sync.log`.

Report: [docs/runs/run-007/REPORT.md](docs/runs/run-007/REPORT.md). The latest
release is `v0.3.0`.
Run-008 (D-30) published the `v0.3.1`
[pre-release](https://github.com/hamiltonia/wow-sync/releases/tag/v0.3.1)
([notes](docs/release/v0.3.1.md)). It fixes setup appearing to hang while
checking a large add-on folder: the check now shows progress and can be
cancelled, and Quit always exits (after any write in progress). Report:
[docs/runs/run-008/REPORT.md](docs/runs/run-008/REPORT.md). The latest release
is `v0.3.1`.
Run-009 (D-31) published the `v0.3.2`
[pre-release](https://github.com/hamiltonia/wow-sync/releases/tag/v0.3.2)
([notes](docs/release/v0.3.2.md)). It fixes conflicting choices that could not
be resolved, a crash that made a restarted computer show setup, click lag, a
misleading "waiting for Dropbox" headline, and re-reading unchanged files.
Report: [docs/runs/run-009/REPORT.md](docs/runs/run-009/REPORT.md).
Run-010 (D-32) published the `v0.3.3`
[pre-release](https://github.com/hamiltonia/wow-sync/releases/tag/v0.3.3)
([notes](docs/release/v0.3.3.md)). It adds a per-add-on change history that
shows what changed, from which computer, and why. It also adds live sync
progress, and makes quiet idle passes about three times faster. Report:
[docs/runs/run-010/REPORT.md](docs/runs/run-010/REPORT.md).
Run-011 (D-33) published the `v0.4.0`
[pre-release](https://github.com/hamiltonia/wow-sync/releases/tag/v0.4.0)
([notes](docs/release/v0.4.0.md)). It adds add-on settings (WTF
`SavedVariables`) sync. Setup is guided, with consent per account, a
settings master, plain-language statuses, pause, and recovery from the
GUI. Its decisions await owner review in
[DECISIONS-FOR-REVIEW.md](docs/runs/run-011/DECISIONS-FOR-REVIEW.md). Report:
[docs/runs/run-011/REPORT.md](docs/runs/run-011/REPORT.md).
Run-012 (D-34) published the `v0.4.1`
[pre-release](https://github.com/hamiltonia/wow-sync/releases/tag/v0.4.1)
([notes](docs/release/v0.4.1.md)). It speeds up small publishes, shows
what a pass is doing, adds a live Log tab, a Computer and group panel to change
folders or groups after setup, and a prompt, visible Quit. Decisions:
[DECISIONS-FOR-REVIEW.md](docs/runs/run-012/DECISIONS-FOR-REVIEW.md). Report:
[docs/runs/run-012/REPORT.md](docs/runs/run-012/REPORT.md).
Run-013 (D-36, D-37) published the `v0.5.0`
[pre-release](https://github.com/hamiltonia/wow-sync/releases/tag/v0.5.0)
([notes](docs/release/v0.5.0.md)). It replaces per-add-on reconciliation with
snapshot sync: add-ons are saved on demand, settings sync automatically and
stay linked to their add-ons, and History offers restore and undo. Decisions:
[DECISIONS-FOR-REVIEW.md](docs/runs/run-013/DECISIONS-FOR-REVIEW.md). Report:
[docs/runs/run-013/REPORT.md](docs/runs/run-013/REPORT.md). The latest release
is `v0.5.0`.
Repository layout: [docs/REPO-MAP.md](docs/REPO-MAP.md).

This repository (`hamiltonia/wow-sync`) is the permanent project home. It is not
yet the application. Work beyond an approved run plan needs a new approval.

## Read in this order

1. [SPEC.md](SPEC.md): product intent, constraints, user scenarios and success.
2. [ACCEPTANCE.md](ACCEPTANCE.md): observable acceptance obligations and evidence.
3. [ENGINEERING.md](ENGINEERING.md): agentic delivery, quality and repository contract.
4. [AGENTS.md](AGENTS.md): concise entry point for agents.
5. [docs/OWNER-DECISIONS.md](docs/OWNER-DECISIONS.md): recorded owner decisions,
   approved model policy, run limits, data/machine scope and open questions.

The `.github` directory contains a short Copilot instruction entry point that
points back to these documents instead of duplicating requirements.

## Authority and approval

- The owner supplied twelve interview rounds behind this draft.
- Owner-confirmed product decisions are incorporated in SPEC.md.
- Acceptance procedures and engineering controls operationalize those decisions
  and remain subject to review of this complete bundle.
- Technical choices are deliberately not prescribed where intent is sufficient.
- Unresolved feasibility questions are explicit gates, not permission to guess.
- The owner must approve the specification and a run/budget proposal before
  implementation begins.
- Passing tests does not authorize public publishing.

If documents conflict, stop and request a correction. Do not choose whichever
interpretation is easiest to implement.

## Product in one paragraph

A public, MIT-licensed Rust application with a GPUI interface remains available
in the tray on Windows and macOS. It uses the user's Dropbox desktop client to
share installed WoW addons across computers, automatically selecting demonstrably
newer compatible addon releases. Saved addon settings follow a selected master,
with per-addon exceptions and deliberate pushes from other computers. Users see
what actually applied on each computer, can resolve item-level ambiguity, and
can recover code and associated settings without a terminal.

## Important decisions that must not be lost

- Windows x64/ARM64 and macOS Apple Silicon/Intel are first-release targets.
- WoW variants are isolated, including explicitly enrolled test/PTR/beta clients.
- "Forever" is the owner's name for a separate, newer installation, not Classic
  Era. Verify its actual metadata; do not silently relabel it.
- CurseForge or another updater obtains releases. This app synchronizes installed
  copies rather than becoming an addon marketplace/updater.
- Code and settings have different reconciliation rules.
- Settings are not permanently manual-only: selecting a master enables automatic
  sharing for all addon settings, including newly discovered addons.
- Deliberate competing settings choices are never merged.
- Additions and deliberate removals propagate, including removal of active saved
  settings; older recovery points preserve the removed code and settings.
- Three history states means current plus two previous, per addon, independently
  for code and settings, with explicit temporary safety exceptions.
- A rejected bad addon release must not return from an offline computer.
- Retiring a computer is explicit, preserves history, and requires re-enrollment
  before new changes from that identity are accepted.
- An unfamiliar client can be enrolled after guided identity/safe-scope validation;
  its name alone is not permission to transfer or cross variant boundaries.
- Idle background private resident memory must be at most 100 MiB in aggregate;
  50 MiB is a stretch goal. GPU allocations are reported separately.
- Safe synchronization starts within ten seconds of complete local readiness.
- Other numeric performance gates require measurement and an approved proposal.
- Anonymous crash/performance reporting is default-on with a clear opt-out,
  constrained by the privacy contract.
- Real Dropbox validation on Windows and macOS is required before public release.
- Initial public builds may be unsigned with honest installation warnings.
- App upgrades are initially notification plus guided manual installation.
- The owner approves an early UI prototype and the release candidate.
- The Opus 5.5 orchestrator coordinates; workers implement. Propose a budget first.

## How to use this seed

The specification is approved (D-03). An orchestrator should then propose a bounded initial run
covering repository bootstrap and feasibility, with an explicit worker/model
policy and budget. Do not start by implementing every screen or choosing a
snapshot format.

The first technical work should establish whether the framework, tray lifecycle,
four architectures, memory target, addon identity/version evidence, saved-state
scope and provider behavior can satisfy the intent. Problems discovered there
must become owner decisions before a large implementation investment.

## Not included or authorized

- No product features or application behavior beyond the approved run plans
  (latest: run-004, D-24).
- No worker/model or budget authority beyond the recorded run approvals.
- No access to real WoW installations, Dropbox data, accounts or credentials,
  except the scopes recorded in D-08, D-09 and D-14.
- No cloud service, telemetry vendor, paid subscription or public publishing.
- No automatic migration or deletion of old CMD/PowerShell data or jobs.

These are intentional boundaries of a specification handoff, not missing
features to silently fill in.
