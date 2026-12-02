# R13-fix1: coverage restored and app/engine follow-ups

Role: implementation, claude-sonnet-5.5. Read [COMMON.md](COMMON.md),
[../PLAN.md](../PLAN.md), [../evidence/R13-engine.md](../evidence/R13-engine.md),
[../evidence/R13-app.md](../evidence/R13-app.md) and
`tests/RETIRED-CASES.md`.

- **You own:** `crates/wow-sync-snap`, `crates/wow-sync-app`,
  `tests/required-cases.toml`, `tests/RETIRED-CASES.md`,
  `docs/ARCHITECTURE.md`, `docs/REPO-MAP.md`.
- R13-review runs at the same time and only writes its evidence file.
  Findings from it come later in a separate packet.

## Items

1. **R-02 and A-46 coverage (safety boundary).** `wow-sync-snap/src/variant.rs`
   was copied from `wow-sync-core` without its unit tests, and R13-app
   retired `R-02:core` and `A-46:core`. Port the variant tests from the
   deleted core (`git show 195d95e:crates/wow-sync-core/src/variant.rs`,
   plus `bpsv.rs`) to the copied code, adapting names only. Every
   behaviour those tests checked must still be checked: Forever recognised
   and never called Classic Era, metadata disagreement refused, inactive
   product, ambiguous builds, known product in the wrong folder, invalid
   product code, unfamiliar product needs guided confirmation, consent alone
   does not confirm, a stale digest is rejected. Register them as
   `R-02:snap` and `A-46:snap` and move those two IDs from "retired" to
   "re-pointed" in `tests/RETIRED-CASES.md`. If a behaviour no longer exists
   in the copied code, restore it from core and test it.
2. **Other retired cases for kept behaviour.** Check each retired case in
   `tests/RETIRED-CASES.md` against SPEC v2. Where the behaviour still
   exists (for example: the service reopens after a panic; a saved target
   without a loadable enrollment offers setup; lookups never interrupt a
   running pass; log lines carry no paths; the quit button naming), make
   sure a current test covers it and is a required case. List each decision
   in your evidence: re-pointed, new test, or truly retired (with why).
3. **Save progress (OD-3).** The engine emits no progress while it reads and
   compresses add-ons. Emit progress events with files and bytes done and
   total during the save's read and compress stage, and during extract and
   swap on apply. The app shows the counts in the headline and the progress
   bar. Keep it cheap: no more than a few events per second.
4. **Own computer on the Computers page** shows "Not heard from yet". It
   should show this computer's own state ("This computer", last save or
   apply time).
5. **Simultaneous first start** created two groups in the R13-app lab.
   Find why. If two computers starting setup at the same moment against the
   same empty Dropbox folder can create two groups, make the second join
   the first (or ask), and test it.
6. **Tests for the two late R13-app fixes:** Restore is hidden on the
   current history entry; "1 file" wording.
7. **Docs prose:** `docs/ARCHITECTURE.md` and `docs/REPO-MAP.md` describe the
   current crates (`wow-sync-snap`, `wow-sync-adapters`, `wow-sync-app`,
   `xtask`) and the snapshot model, briefly.
8. **Release-build measurement:** build `--release` and, on a copy of the
   owner-size lab in `D:\WoWSyncLab\R13-fix1\`, record a Save add-ons
   (fresh copy, and repeated), with the headline text and progress seen.

Not in scope: notification toggles and diagnostics export (dropped; the
orchestrator lists them for the owner), button widths.

## Finish

Follow COMMON.md. Evidence at `docs/runs/run-013/evidence/R13-fix1.md`.
