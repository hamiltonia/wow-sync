# R13-fix5 evidence (H1, H4)

Branch run013/R13-fix5 from main 4ffb961.

## Status
| Item | Status |
| --- | --- |
| H1 lab launch never discovers the real install/Dropbox/state | Fixed; unit-tested. Not exercised by launching the app (synthetic stand-in only). |
| H4 same-minute names differ | Fixed; unit-tested. |

## H1
- `--dev`, `--install`, `--state` or `--provider` makes the launch a lab launch (`Args.lab`). A lab launch without `--state` uses a temp state folder, never `%LOCALAPPDATA%\WoWSync`.
- Setup's "Look for the game" goes through `lookup_for_setup`; in a lab launch it never calls discovery (`discover_wow`, `find_dropbox`) and fails with the enrolment error instead. `dev_enroll` now returns its failure reason.
- Test: `app::tests::r13fix5_h1_a_lab_launch_never_calls_real_discovery_and_shows_why_it_stopped` (discovery stand-in panics if called; ordinary launch still calls it).
- Fail before: with the lab guard disabled the test panicked `real discovery must not run in a lab launch` (app.rs:2353).
- The user-chosen "Choose game folder" picker still works (explicit user action).

## H4
- Names now include seconds: `settings from LENOVOFISH, 2 Dec 03:41:07` (always; `util::local_stamp`). Alternative: seconds only on collision (rejected: names would change between views). Two saves in the same second remain indistinguishable by name (internal id still shown small).
- Tests: `model::tests::r13fix5_h4_two_snapshots_in_one_minute_have_different_names`, `util::tests::r13fix5_h4_local_stamp_includes_seconds`.
- Existing test `r13fix4_g6_history_rows_...` expectations updated to the new format (`:00`/`:40` seconds); no assertion removed.
- Fail before (on pre-fix code):
```
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.50s
     Running unittests src\lib.rs (target\debug\build\wow-sync-snap/fa140acf2834ea8a\out\wow_sync_snap-fa140acf2834ea8a.exe)

running 1 test
test util::tests::r13fix5_h4_local_stamp_includes_seconds ... FAILED

failures:

---- util::tests::r13fix5_h4_local_stamp_includes_seconds stdout ----

thread 'util::tests::r13fix5_h4_local_stamp_includes_seconds' (19228) panicked at crates\wow-sync-snap\src\util.rs:189:9:
assertion `left != right` failed
  left: "2 Dec 03:41"
 right: "2 Dec 03:41"
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    util::tests::r13fix5_h4_local_stamp_includes_seconds

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 45 filtered out; finished in 0.00s

error: test failed, to rerun pass `-p wow-sync-snap --lib`

```
  App test (pre-fix): `left: "settings from A, 2 Dec 03:41"` vs `right: "settings from A, 2 Dec 03:41:00"`.

## GUI/doc texts changed
- Every snapshot name in History, Log and messages gains seconds.
- New setup error in lab launches: "The test folders could not be used (<reason>). Developer mode does not search for the real game or Dropbox."
- `docs/release/v0.5.0.md` example updated.
- Cases registered in `tests/required-cases.toml` (R13-fix5 section).

## Verify
- `cargo xtask verify --tier offline`: PASS (fmt, clippy, test, required-cases, deny, markdown-links).
- `cargo xtask verify --tier native`: PASS.

## Open issues
- No GUI launch performed; the lab error is shown through the existing notice path (unit-level only).