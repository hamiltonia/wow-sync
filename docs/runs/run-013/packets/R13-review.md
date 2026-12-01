# R13-review: data-safety review of snapshot sync

Role: review, claude-opus-5.5. Read [COMMON.md](COMMON.md),
[../PLAN.md](../PLAN.md), `SPEC.md` (version 2) and `ACCEPTANCE.md`
(version 2).

- Review the merged `run013/R13-engine` and `run013/R13-app` changes on
  `main` (the orchestrator names the commit range).
- Write only `docs/runs/run-013/evidence/R13-review.md`. Do not change code.
  You may build and run tests in your worktree and use
  `D:\WoWSyncLab\R13-review\` for experiments.

## Focus

1. **Apply and swap atomicity.** Every path from download to swap: hash
   check before extract, staging on the same volume, the WoW-running check
   immediately before the swap, and the live folder untouched on every
   failure (including a crash between the two renames, and a locked file).
2. **Linking.** Settings never land over add-ons other than the linked
   ones (R-07), including after a failed add-ons step.
3. **No loss.** Every R-08 case: both settings copies reach history before
   the prompt; unshared settings are published before a save is applied;
   unsaved add-ons go to the local backup before being replaced. Two saves
   close together (A-52).
4. **Retention and pruning.** Linked add-ons and conflict snapshots are
   never pruned; pruning never deletes a snapshot that might still be
   arriving; retention minimum 1; concurrent pruning by two computers.
5. **Publish integrity.** Temp name, rename, then description; readers
   ignore incomplete archives; the hash and size are checked; no partial
   description is accepted.
6. **Restore and undo.** Offline peers follow a restore; undo restore and
   undo last sync work and do not lose the state they replace.
7. **Upgrade.** v0.4 enrollment read correctly; v0.4 Dropbox data never
   written except through the explicit removal, which names what it
   removes.
8. **Boundaries.** No writes outside the WoW `Interface\AddOns`,
   `WTF\Account`, the app state and the group's Dropbox folder.
   `WTF\Config.wtf` is never touched. Archive extraction refuses path
   traversal, absolute paths, links and reserved names.
9. **Quiet checks.** No content reads or hashes on an idle check; no status
   change or redraw without a real change (A-50).
10. **Resource use.** Streaming throughout; nothing proportional to the
    archive size held in memory.
11. **Retired requirements.** The required cases removed by R13-app are all
    for deleted behaviour, and every SPEC v2 acceptance row has a test or an
    R13-check item.

## Reporting

Number findings F1, F2, … with severity (blocker, major, minor), file and
line, the failing scenario and a suggested fix. Say clearly which areas you
checked and found sound. Commit your evidence and reply with the SHA and a
count of findings per severity.
