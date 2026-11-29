# Run 012 report

Approval: D-34. Result: **`v0.4.1` pre-release**, fixing the owner's v0.4.0
usability report. Every judgment call is in
[DECISIONS-FOR-REVIEW.md](DECISIONS-FOR-REVIEW.md) (OD-01 to OD-25). No
critical or major findings remain open. The known limits are below and in the
[release notes](../../release/v0.4.1.md).

## Owner request and delivery

| Owner request | Delivered |
|---|---|
| "it's not quick" | Publishing no longer rehashes every shared object (OD-01, OD-15, OD-19). One small change takes about 3.2 s, down from 9.5 s. 40 small changes take 3.4 s, down from 8.9 s. A pass with no change takes about 0.3 s. The first publish and a new computer's first apply are unchanged within noise (OD-25). |
| "I can't tell what it's doing" | While a pass runs, the headline, Overview, tray tooltip and Quit sheet show the current add-on with fixed totals, e.g. "313 of 35,743 files checked, 1.1 of 3.5 GB". It never shows "Waiting" or "Sync now" while working. The log gets periodic progress lines. |
| "a visible log file in the app" | Activity → Log tails the log live, with a level filter, Copy and Open log file. Every line shown or copied is redacted, including old lines. |
| "no way to change settings after initial setup" | The Computer and group panel can change the WoW folder or the Dropbox folder, list groups and switch group. It uses guided confirmation, refuses a different variant, and is blocked while WoW runs. History is kept and local files are archived. |
| "when I tell it to quit, it doesn't quit … can't tell why" | The tray menu is no longer rebuilt, so the click is no longer lost. Apply stops between add-ons. A "Quit WoW Sync" button is always visible, and every quit step is logged. Measured exits took 0.1–1.3 s, including mid-publish and mid-install, and the next start resumed cleanly. |

## Evidence

- **Implementation:**
  - [evidence/R12-runtime.md](evidence/R12-runtime.md): object trust and
    repair, prompt quit, computer and group operations, planned totals, the
    settings-source hold, and the matched timing trials.
  - [evidence/R12-app.md](evidence/R12-app.md): quit wiring, progress
    wording, the Log tab and redaction, the Computer and group panel, and the
    settings-source card.
- **Review:** [evidence/R12-review.md](evidence/R12-review.md). Three rounds.
  - The first round found two majors: F-1, a same-size corrupt object was
    never repaired, and F-2, the master's folder change broadcast its settings
    unasked.
  - The other findings were minor: F-3 to F-5, RR-1 to RR-3 and FC-1.
  - All are fixed.
- **Independent check:** [evidence/R12-check.md](evidence/R12-check.md). Three
  rounds, run on release-dispatch artifacts only.
  - Round 1 found G1–G3, round 2 found G4, and all are fixed. Round 3, on
    dispatch 46227079375 at `ec61564`, passed every item with no new findings.
  - Memory with the window hidden peaked at 52–64 MiB, against a 100 MiB
    limit.
  - All six v0.3.3 code operations pass, and so do the v0.4.0 settings-sync
    items.
  - Matched timings in round 3: first publish 96.9 s on v0.4.0 and 89.5 s on
    v0.4.1; peer first apply 423.4 s and 430.4 s.
- **Owner data:** I read the owner's Dropbox logs folder and log myself. The
  newest owner log was last written 2026-11-28 12:43, before any check round,
  and has no lab or `--dev` lines.

## Highlights for owner review

- **OD-07, OD-11, OD-12 (safety, not reversible):**
  - An unfamiliar WoW folder or a group switch needs two guided ticks.
  - A different variant is refused, in the app and in the runtime.
- **OD-16, OD-22:** after the settings master changes its WoW folder,
  settings sync pauses until you choose. "Use the group's settings" is
  recommended and keeps the local settings as recovery copies. "Share the new
  folder's settings" needs a second confirmation.
- **OD-15, OD-19:** a shared object is trusted without a reread only when
  this computer checked it within 3 days. Peers' reported failures trigger a
  repair. Repair checks run in the background with a budget.
- **OD-09:** switching group archives this computer's group files rather than
  deleting them.
- **OD-25:** the first publish and first apply did not get faster. Most of
  their time is hashing and Defender scanning. A storage redesign would be the
  next step.

## Deferred or accepted

| Item | Disposition |
|---|---|
| Quit with the window hidden, during a busy pass | NOT RUN by the checker. Tray Quit with the window hidden passed during publish and install in round 1. |
| Real clicks through the folder picker for guided ticks | Covered by the checker using the picker's own controls, plus unit tests. |
| A missing settings-source file | Can't be told apart from "no choice pending" (known limit). |
| A bare account or character name outside a path | Not redacted (known limit). |
| Group member count | Can include a computer that left the group (known limit). |
| First publish and apply speed | Unchanged. A candidate for the Dropbox storage redesign (fewer, compressed archives), which needs a separate approval. |

## Process notes

- Workers stopped early several times. Each reply was checked against the
  packet and the worker was sent back with the remaining items.
- Single-trial timings proved misleading (OD-25). Use matched, alternating
  trials for speed claims.
- Usage: about 5,274 AIU ([USAGE.md](USAGE.md)).
