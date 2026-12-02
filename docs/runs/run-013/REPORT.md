# Run-013 report: snapshot sync (v0.5.0)

**Result:** `v0.5.0` pre-release published
([notes](../../release/v0.5.0.md)). Approved by D-36, extended by D-37.

## What was built

WoW Sync was refactored from per-add-on reconciliation to snapshot sync
(SPEC v2):
- **Add-ons:** saved only when you press **Save add-ons**.
- **Settings:** published automatically when WoW closes, and linked to the
  add-ons they were saved with.
- **Archives:** tar+zstd. Dropbox keeps 3 add-ons and 5 settings snapshots
  per variant by default.
- **Size of the change:** the core, runtime and proto crates were removed
  (about −89k lines) and replaced by `wow-sync-snap`. 140 required cases were
  retired with reasons ([RETIRED-CASES.md](../../../tests/RETIRED-CASES.md)).

## Verification

| Check | Result |
|---|---|
| R13-review, R13-recheck (opus) | F1–F14 and N1–N5 found and fixed |
| R13-check (dispatch artifact) | do not release: G1–G6; incident OD-7 |
| R13-check2 | G1–G5 fixed, scenarios 1–8 pass; HOLD for H1–H4 |
| R13-check3 (run 46816201442) | PASS: H1, H4, smoke, no outside writes |
| `cargo xtask verify` offline and native | PASS on every merge |

Measured on Windows x64:
- **Memory:** 34.6 MiB idle with the window hidden; at most 50.3 MiB during
  an owner-size save.
- **Quit during a save:** 0.4–1.9 s.
- **Owner-size first save:** about 500 s cold, because the files are scanned
  (likely Defender, OD-3); 16 s warm.
- **Apply:** about 47 s.
- **Archive:** 3.23 GB for 3.75 GB of add-ons.

## Accepted gaps

- **H2:** two timestamps on folders under the real `WoW\Data` changed. Not
  attributed to the app, which never writes there.
- **H3:** the absence of check timings in normal (non-dev) mode is covered
  only by a unit test.
- **Not checked by workers:** real Dropbox, macOS, and the non-dev upgrade
  path on the owner's computers.

## Incidents

- **OD-7:** a verifier's bare `--help` wrote two small files into the owner's
  real state and Dropbox. Both were removed under D-37. `--help` now exits
  cleanly, and `--dev` never falls back to real discovery (H1).
- **Disk:** worker labs that were never deleted grew to 273 GB and filled
  drive D:. They were deleted under D-37, and workers must now delete their
  own lab (COMMON.md).

## Owner review

The judgment calls recorded during the run are OD-1 to OD-8 in
[DECISIONS-FOR-REVIEW.md](DECISIONS-FOR-REVIEW.md).

## Usage

5,220.9 AIU by the orchestrator-session measure, against a 15,000 ceiling.
13 worker launches (12 approved, plus 1 under D-37). See [USAGE.md](USAGE.md).

## Owner field report

- **2026-12-02:** the owner reported that two of his computers, RYZENFISH and this one, run v0.5.0 with data syncing over his real Dropbox. This is the owner's own observation; no worker reproduced it.

