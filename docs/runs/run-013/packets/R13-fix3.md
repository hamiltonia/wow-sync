# R13-fix3: R13-recheck findings N1–N5

Role: implementation, claude-sonnet-5.5. Read [COMMON.md](COMMON.md),
[../evidence/R13-recheck.md](../evidence/R13-recheck.md) (findings with
locations, scenarios and scratch tests in its appendix),
[../evidence/R13-fix2.md](../evidence/R13-fix2.md) and `SPEC.md` R-06, R-08,
R-10 and R-11.

- **You own:** `crates/wow-sync-snap`, `crates/wow-sync-app`,
  `tests/required-cases.toml`.
- R13-check is testing the previous build at the same time; do not touch
  its lab or evidence.
- Each fix gets a test that fails without it (port the recheck scratch test,
  inverted), registered under `R13-fix3:*`.

## Items

1. **N1 (major):** a deliberate large settings deletion must be shareable.
   Keep the F2 safeguard for automatic publishing, but the problem it shows
   must offer an explicit, confirmed action, "Share this computer's
   settings as they are", beside "Apply the group's settings". The
   confirmation says how many files will be removed for every computer and
   that the previous settings stay in History. Save add-ons must not
   silently reuse the old settings in this state: it either asks the same
   question or saves the current settings after the same confirmation.
2. **N5:** a conflict with no current group settings must not be hidden.
   Never show "Up to date" while any refusal ("Choose what to do about the
   settings conflict first") is possible. Make the state answerable, or
   clear it as in F1. Add a general test: for each refusal reason the
   engine can return, the headline is not "Up to date".
3. **N2:** "Keep mine" never publishes an empty or lost-settings snapshot
   without the N1 confirmation.
4. **N3:** recovery of an interrupted swap never deletes a live folder that
   was created or changed after the crash. Keep it (move it to the local
   backup) and roll back or forward around it.
5. **N4:** rewrite the R13-fix2 crash tests so each one stops the engine
   at the crash point, then opens a new engine on the same folders and
   checks recovery, as the recheck appendix does.

## Finish

Follow COMMON.md. Evidence at `docs/runs/run-013/evidence/R13-fix3.md`, with
a status line per item. Note any GUI text added (for R13-check to confirm on
screen).
