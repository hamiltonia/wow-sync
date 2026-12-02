# R13-fix5: H1 and H4 from R13-check2

Role: implementation, claude-sonnet-5.5 (launch 12 of 12). Read
[COMMON.md](COMMON.md) and `../evidence/R13-check2.md` (H1, H4).

1. **H1 (must):** when `--dev` (or any of `--install`, `--state`,
   `--provider`) is given, the app never discovers or reads the real WoW
   install, real Dropbox or real state. An invalid lab fixture (for example
   no `.flavor.info`) shows the error and stops: no fallback to real
   discovery. Test: a dev launch with an invalid fixture reaches the error
   and the discovery code is never called (inject a discovery stand-in that
   fails the test if used).
2. **H4 (must):** two snapshots of the same kind from the same computer
   in the same minute have different names in History and Log, without
   internal ids (for example add seconds, always or only when needed). Test
   with two saves in one minute. Update every GUI text this changes and
   `docs/release/v0.5.0.md` if it names the format.

Do not change other behaviour. Show each new test failing on main before
the fix (record the output). Register cases in `tests/required-cases.toml`.
Evidence: `docs/runs/run-013/evidence/R13-fix5.md`.
