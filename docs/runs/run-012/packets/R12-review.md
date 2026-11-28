# R12-review: safety review of run-012

Role: review, claude-opus-5.5. Read [COMMON.md](COMMON.md) and
[../PLAN.md](../PLAN.md). This is read-only review: you write only your
evidence file, `docs/runs/run-012/evidence/R12-review.md`.

Review the merged R12-runtime and R12-app changes on `main`, using
`git diff <run-012 base>..main`. The orchestrator gives you the base SHA.

Focus on these areas:

1. **Object trust (Q12-1).**
   - Can skipping the reread make a peer apply corrupt or missing data, or
     publish a state that references missing objects? Consider a
     half-written object from a crash, a Dropbox conflicted copy, a
     cloud-only placeholder, a wrong size, and the cache being stale after
     the file is replaced.
   - Is the apply-time hash check intact?
   - Can the folder skip publish a tree whose blobs are absent?
2. **Prompt quit.**
   - Can quit at the new safe points leave a partial state record, a
     half-installed add-on without recovery, or a lost settings capture?
   - Does resume repeat or lose work?
3. **Computer and group operations.**
   - Variant boundaries (R-02) and guided identity on folder change.
   - Never create a group silently.
   - Retirement and re-enrollment rules on group switch.
   - No add-on or settings data moved or deleted.
   - WoW-running gate.
   - History and recovery kept.
4. **Log tab.**
   - Privacy: no account or character names or absolute paths added.
   - Bounded memory and file reads.

## Severity

Grade each finding critical, major, minor or note, with file:line, the
scenario, and a suggested test.
