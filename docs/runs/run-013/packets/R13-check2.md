# R13-check2: final targeted verification of the v0.5.0 candidate

Role: verification, gpt-6.1-sol (launch 11 of 12). Read [COMMON.md](COMMON.md),
[R13-check.md](R13-check.md), `../evidence/R13-check.md` (G1–G6),
`../evidence/R13-fix3.md`, `../evidence/R13-fix4.md`, `SPEC.md` and
`ACCEPTANCE.md` (version 2).

- Write only `docs/runs/run-013/evidence/R13-check2.md` and lab files under
  `C:\WoWSyncLab\R13-check2\` (drive C: has the space; D: is nearly full,
  do not put archives on D:).
- Verify only the release-dispatch artifact the orchestrator names.
- **Every launch, including `--help` and `--version`, passes
  `--dev --install --state --provider`, all pointing into your lab.** No
  exceptions; check the command line before each run. The previous check's
  bare `--help` wrote into the owner's real state (OD-7).
- Keep at least 15 GB free on every drive you use; delete your lab archives
  at the end.

## Checks

1. **G1–G6 fixed**, each with the observable from `../evidence/R13-check.md`:
   - G1: `--help`/`--version` (with lab flags) print and exit; the lab state
     folder stays empty.
   - G2: Dropbox file count stays within retention (default 3/5, then lowered
     to 1/2): report expected and actual counts and every explained exception.
   - G3: every action a message names is on screen.
   - G4: Quit from window and tray during a save of the owner-size lab copy
     and during an apply: time to exit, what the app said, and that the
     variant folder is intact afterwards.
   - G5: unshared settings are preserved, not relinked or shared.
   - G6: History and Log show readable snapshot names.
2. **Fix3 screens**: the confirmed "Share this computer's settings as they
   are" action, "Apply the group's settings", and the recovered-folder
   warning.
3. **Upgrade (A-49)** from a v0.4.1 lab state built with the v0.4.1 release
   zip, using the real-shaped Dropbox layout (`<Dropbox>\WoW Sync\<group>`):
   no setup screen, group/variant/name kept, data written under the correct
   (not doubled) path. Also start with a pre-existing doubled-path config
   (as R13-fix4 describes) and report the repair.
4. **Free-space refusal**: a save or apply refused before writing, with the
   message shown (simulate with a small virtual disk or lab volume if
   practical; otherwise BLOCKED with reason).
5. **Quiet check**: idle checks change nothing on screen for 10 minutes; the
   check time appears only with `--dev`.
6. **Memory** ≤ 100 MiB private resident idle and during a save.
7. **Scenarios 1–8 smoke**: one pass of each, short.
8. **No writes outside the lab**: modification-time listing (names only) of
   `%LOCALAPPDATA%\WoWSync`, `D:\Dropbox\WoW Sync` and the real WoW folder
   before and after.

Report PASS, FAIL, BLOCKED or NOT RUN per item. Number findings H1, H2, …
with severity and a release recommendation.
