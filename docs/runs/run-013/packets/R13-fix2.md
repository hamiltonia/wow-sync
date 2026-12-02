# R13-fix2: R13-review findings

Role: implementation, claude-sonnet-5.5. Read [COMMON.md](COMMON.md),
[../evidence/R13-review.md](../evidence/R13-review.md) (findings F1–F14 with
locations, scenarios and suggested fixes; the scratch tests are in its
appendix) and [../evidence/R13-fix1.md](../evidence/R13-fix1.md).

- **You own:** `crates/wow-sync-snap`, `crates/wow-sync-app`,
  `tests/required-cases.toml`, `SPEC.md` (only the F12 sentence), and
  `docs/runs/run-013/USAGE`-style user notes in `docs/release/v0.5.0.md`.
- Each fix gets a test that fails without it (port the reviewer's scratch
  test where there is one, inverted to assert the correct behaviour) and is a
  required case under `R13-fix2:*`.

## Must fix (gate for v0.5.0)

1. **F1 (blocker):** a pending settings conflict overtaken by a new save.
   The conflict must either stay visible and answerable, or be resolved by
   the save under the R-08 "a save replaces unshared settings" rule. Either
   way it must never block Save add-ons or Restore with no way out, and the
   headline must never say "Up to date" while something blocks the user.
   Pick the safer option, with both copies kept in history.
2. **F2 (major):** never publish automatically a settings snapshot of a
   missing or empty `WTF\Account` (or one that lost most of its files
   versus the base; choose a clear rule and document it). Show a problem
   instead. Never apply an empty settings snapshot automatically either.
3. **F3 (major):** make the two-rename swap recoverable. Record intent
   before the first rename. On start (and before any check), finish or roll
   back an interrupted swap so the live folder always exists. Backups stay
   reachable by Undo and are pruned to 2.
4. **F4 (major):** after Undo last sync, settings published from this
   computer must link to the add-ons actually installed here (R-07). If
   those add-ons are not a snapshot, do not publish settings automatically;
   show "Add-ons changed here — not saved".
5. **F5 (major):** add tests (or required R13-check items, listed in your
   evidence for the orchestrator to add) for A-22 crash recovery, the A-14
   unshared-settings rule, A-36, A-17, the A-19 failure case, A-03 and
   A-25. Coordinate with what R13-fix1 already restored; do not duplicate.
6. **F6:** Keep theirs applies through the same add-ons-first path.
7. **F7:** validate the description's `archive` field; never delete or
   read outside the kind folder.

## Should fix (do them unless one proves large; report any not done)

8. **F8:** clean up stale `.tmp` publishes (own ones when idle; anyone's
   older than 24 h).
9. **F9:** do not prune an archive whose reference is newer than the
   in-flight window; surface "this snapshot was removed" when a reference is
   permanently missing.
10. **F10:** the v0.4 removal confirmation names the folder, the v0.4 groups
    found and their sizes, and warns that v0.4.1 computers stop syncing.
11. **F11:** map v0.4 groups by their id; run the normal join checks; create
    the v2 group folder and status file during migration (still without
    touching v0.4 data).
12. **F12:** document the `.wowsync` work folder (SPEC R-11 or R-15
    boundaries sentence, release notes), remove it on leaving the group, and
    show its size in Settings.
13. **F13:** hash while extracting and refuse the swap on a mismatch.
14. **F14:** complete the reserved-name list; use one safe-name function.

## Finish

Follow COMMON.md. Evidence at `docs/runs/run-013/evidence/R13-fix2.md`,
listing each finding as fixed (with test) or not done (with reason).
