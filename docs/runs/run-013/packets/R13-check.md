# R13-check: independent verification of the v0.5.0 candidate

Role: verification, gpt-6.1-sol. Read [COMMON.md](COMMON.md),
[../PLAN.md](../PLAN.md), `SPEC.md` (version 2) and `ACCEPTANCE.md`
(version 2).

- Write only your evidence file, `docs/runs/run-013/evidence/R13-check.md`,
  and lab files under `D:\WoWSyncLab\R13-check\`.
- Verify only the **release-dispatch artifact** the orchestrator names.
  Never use a local build.
- Check every launch you make: `--dev --install --state --provider`, all
  pointing into your lab. Use at least two lab computers sharing one lab
  Dropbox folder.

## Checks (PLAN gates)

1. **Scenarios 1–8** of `SPEC.md` §4 through the GUI, with the headline,
   tray tooltip and prompt text you saw. Include:
   - both conflict prompts (settings conflict; unsaved add-ons);
   - a restore, then an offline computer returning and following it;
   - a half-delivered archive (truncate a copy, or remove its description)
     shown as waiting and never applied, then applied once complete;
   - WoW running: simulate with the lab's WoW-process stand-in, if the
     candidate supports one; otherwise report how you checked it.
2. **Performance** on a copy of the owner-size lab: Save add-ons time and
   archive size, settings publish time, a full apply time and a quiet check
   time. Compare with v0.4.1 (release zip) where the operation has an
   equivalent. Use the app's log timings.
3. **Memory** ≤ 100 MiB private resident with the window hidden, idle and
   during a save. Report idle CPU.
4. **Idle tray.** The tray icon, tooltip and headline stay unchanged across
   10 minutes of idle checks (A-50).
5. **Dropbox file count** is bounded by retention: at most (add-ons +
   settings retention) × variants archives plus their descriptions, and one
   status file per computer. Change retention and see pruning respect it
   and the link protection.
6. **Upgrade** from a v0.4.1 lab state (built with the v0.4.1 release zip):
   the group, variant and name are kept without setup; "No snapshot yet" is
   shown; the v0.4 Dropbox data is unchanged until the explicit removal;
   the removal names what it removes.
7. **Undo.** Undo last sync on this computer, and undo restore.
8. **Quit** from the tray and window while idle and during a save: report
   the time to exit and what the app said.
9. **No writes outside the lab** (compare a listing of the owner folders'
   modification times before and after, without reading their contents).

## Reporting

Report PASS, FAIL, BLOCKED or NOT RUN for each item, with what you
observed. Number findings G1, G2, … with a severity.

## Added after R13-fix2

10. **A-17 and A-25** (no automated test): check them as written in
    `ACCEPTANCE.md`, or report BLOCKED with the reason.
11. **Screens not yet seen:** the v0.4 removal confirmation names the
    folder, the v0.4 groups and their sizes, and warns that v0.4.1
    computers stop syncing (F10); Settings shows the size of the `.wowsync`
    work folder (F12); after a save replaces unshared settings, how the
    user is told to restore them (A-14).
12. **F2:** emptying `WTF\Account` on one lab computer shows a problem and
    publishes nothing.
