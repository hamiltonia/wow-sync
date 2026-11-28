# R12-check: independent verification of the v0.4.1 candidate

Role: verification, gpt-6.1-sol. Read [COMMON.md](COMMON.md) and
[../PLAN.md](../PLAN.md).

- Write only your evidence file, `docs/runs/run-012/evidence/R12-check.md`,
  and lab files under `D:\WoWSyncLab\R12-check\`.
- Verify only the **release-dispatch artifact** the orchestrator names.
  Never use a local build.
- Check every launch you make: `--dev --install --state --provider`, all
  pointing into your lab.

## Checks (PLAN gates)

1. **Publish timing on an owner-size lab.**
   - Time the v0.4.0 release zip against the candidate on the same lab,
     for:
     - the first publish;
     - a pass with no change;
     - one small change;
     - about 40 add-ons with small changes.
   - Use the app's own log timings.
2. **Progress.** The headline or status shows the current step with counts
   during a long publish and apply. It never shows "Waiting" or "Sync now"
   while a pass runs. Take screenshots.
3. **Quit.**
   - From the tray and from the window, both with the window hidden and
     shown, while idle, during a long publish, and during an install.
   - The app exits within 2 s, or shows the waiting sheet within 1 s and
     then exits.
   - The next start resumes, with no partial state record and nothing
     re-uploaded that was done. The quit lines appear in the log.
4. **Log tab.** It is live, the filter works, and Copy and Open log file
   work. It is privacy-clean.
5. **Computer and group.**
   - Change the WoW folder: same variant (kept), different variant
     (refused or guided).
   - Change the Dropbox folder: same group (works), missing or other group
     (refused).
   - List groups, and switch group with confirmation. Afterwards, a second
     lab computer still sees this one as expected under the retirement
     rules.
   - Nothing is written outside the lab.
6. **Regression.**
   - The v0.4.0 settings-sync items: consent, master, choose, restore and
     G13/G16 convergence.
   - All six v0.3.3 code-sync operations.
   - Memory with the window hidden is ≤ 100 MiB.
7. **Owner data untouched.** Do not read or write the owner's state. The
   orchestrator checks the owner's log.

## Reporting

Report PASS, FAIL, BLOCKED or NOT RUN for each item, with what you
observed. Number findings G1, G2, … with a severity.
