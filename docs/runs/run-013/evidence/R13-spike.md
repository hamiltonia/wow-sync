# R13-spike: archive format and snapshot cost

Worker: R13-spike, claude-sonnet-5.5 (as assigned; not independently verifiable
from inside the session). Branch `run013/R13-spike`, from main 5be4925.
No product code changed. Bench program and data are outside the repo, in
`D:\WoWSyncLab\R13-spike\` (`bench\` crate, `src\` copies, `bench.log`).
The driver script is [R13-spike/run-bench.ps1](R13-spike/run-bench.ps1); the
Rust bench source is not committed.

## Lab and method

- Sources copied read-only with `robocopy /E` (no `/MIR`) from the real
  `_forever_`; all work used the copies. Account copy excluded `*.bak`,
  `*.old`, `config-cache.wtf`, `bindings-cache.wtf`, `macros-cache.txt`.
- Disk: `D:` is an SSD (the machine has a Sabrent Rocket 4.0 1 TB and an
  SK hynix SSD; I could not map which holds `D:`). Both report SSD.
- **Defender real-time protection: ON** (read only; nothing changed).
- Release build, single process per operation, 3 runs per cell, median
  (range) shown. Memory is the process peak **private** bytes
  (`PeakPagefileUsage`) from `GetProcessMemoryInfo`; the peak working set was
  1 to 3 MiB higher. Streaming everywhere (1 MiB buffers).
- Tree totals:

| Tree | Files | Folders | Bytes | Largest file |
|---|---|---|---|---|
| AddOns | 35,852 | 1,399 | 3,746,522,953 (3.49 GiB) | 18,428,311 |
| Account (filtered) | 109 | 14 | 1,281,715 | 474,508 |

## AddOns results (owner size)

Times in seconds. "Verify" is a SHA-256 per file of source vs extracted
tree (22 s each, run once per candidate; all 35,852 files **matched** for every
candidate). Extract includes creating 35,852 files under Defender.

| Candidate | Archive bytes | Ratio | Create | Hash | Extract | Create mem | Extract mem |
|---|---|---|---|---|---|---|---|
| zip deflate L6 (default) | 3,304,014,663 | 88.2% | 60.3 (60.1-60.3)* | 2.0 (2.0-2.1) | 58.0 (55.0-59.8) | 23.4 MiB | 14.7 MiB |
| zip deflate L1 | 3,528,802,885 | 94.2% | 28.1 (27.9-28.7) | 2.1 (2.1-2.2) | 55.3 (54.9-56.8) | 23.4 MiB | 14.7 MiB |
| zip zstd L3 | 3,334,464,290 | 89.0% | 21.0 (20.8-21.1) | 2.0 (1.9-2.0) | 54.7 (53.5-54.8) | 23.0 MiB | 17.0 MiB |
| tar+zstd L1 | 3,256,077,211 | 86.9% | **8.3** (8.2-8.4) | 2.0 (1.9-2.0) | 36.1 (35.8-37.2) | 7.3 MiB | 4.7 MiB |
| tar+zstd L3 | 3,230,753,187 | 86.2% | 13.3 (13.2-13.5) | 2.0 (1.9-2.0) | **35.4** (35.2-35.8) | 9.4 MiB | 5.9 MiB |
| tar+zstd L9 | 3,204,176,694 | 85.5% | 42.6 (42.2-44.3) | 1.9 (1.9-2.0) | 35.6 (35.5-35.6) | 20.8 MiB | 7.9 MiB |

\* The first zip deflate L6 run took **659.6 s**, then 60.3 and 60.1 s on
runs 2 and 3. The first create read files that had just been copied and had
never been read by anything else. The likely cause is Defender's first scan
of new files, but I did not prove that. The first create of every other
candidate ran after that warm-up, so a truly cold first Save may be much
slower than the table. Treat it as a risk (below).

Hash is about 1.6 GB/s (2 s for 3.3 GB). The hash cost is the same for every format.

The add-on data is mostly incompressible (audio `.ogg`, textures, already
compressed). Only 12 to 15% is saved at any level, so the size gap between the
candidates is under 6%, and the choice is about speed, memory and safety.

## Account (settings) results

All candidates finish create, hash, extract and verify in well under 0.1 s
(create 0.01 to 0.04 s, extract 0.04 s, 1 to 5 MiB, one outlier of 1.1 s on a
first zip run). Sizes: zip deflate L6 184,671; deflate L1 284,503; zip zstd L3
176,221; tar+zstd L1 134,911; L3 128,663; L9 112,428 bytes. Every extracted tree
matched. Settings cost is irrelevant to the choice. Tar+zstd is smallest.

## Change check (size and mtime walk)

Compared with a stored record (path, size, mtime in ns), single thread, `walkdir`:

| Tree | First walk after recording | Runs 2-6 (warm) |
|---|---|---|
| AddOns (35,852 files) | 73 ms (record write) | 63-72 ms, `unchanged=true` |
| Account (109 files) | 8 ms | 1-4 ms |

I could not measure a truly cold (uncached) walk without dropping the cache,
which needs admin; I did not do that. The files had been read recently, so
these are warm numbers. Idle checking is cheap: about 0.07 s per 60 s cycle,
no hashing.

## Safety checks (crafted archives, lab only)

Entries tried: `../escape.txt`, `..\escape2.txt`, an absolute `D:\...` path,
`sub/../../escape3.txt`, a symlink entry pointing outside, and a file written
through that symlink. Nothing was written outside the lab. Findings:

| Reader | `..` entries | Absolute path | Symlink entry |
|---|---|---|---|
| zip 9.9 `enclosed_name()` | returns `None` (reject) | **re-roots** to `WoWSyncLab\...` under the destination | `is_symlink()` true; reader does not stop it |
| zip 9.9 `extract()` | fails with "Invalid file path", 0 files written | same | not tested beyond the failure |
| tar 0.4.46 `unpack()` | **silently skips** the entry (no error) | strips the root and **re-roots** | **creates a real symlink** pointing outside the destination; the follow-up write through it failed only because of a canonicalize error (`Access is denied`) |

So **neither reader is safe to call blindly.** The engine must walk entries
itself, accept only plain regular files and directories (reject symlink,
hardlink, device, any `..`, root or drive component, and any name that is not
a clean relative path, including backslash forms), and treat a skipped or
rejected entry as a failed extraction. This is a small amount of code in
either format. Tar needs it more, because `unpack()` actively creates
symlinks and drops bad entries without an error.

## Long paths and non-ASCII names

Synthetic tree: depth-9 folder chain, 636 characters in the deepest path
(far beyond MAX_PATH), a 200-character file name, and names with Japanese,
Cyrillic, accented NFC, accented NFD (`e` + U+0301), an emoji, spaces and
brackets. Created, archived and extracted with all three formats; the extracted
tree matched the source byte for byte and name for name (3 of 3 `true`). Rust
`std` handled long paths without extra `\\?\` handling. The NFC and NFD
names stay distinct (neither format normalises). `UPPER.lua` and `upper.lua`
collide on NTFS, so only one was created; that is an NTFS fact, not an archive
issue. Not tested: macOS extraction of these names, or invalid UTF-16 names.

## Truncated archives

Tested on the largest-three-folder subset of AddOns (about 500 MB, 7,400 files
for tar), truncated at 50%, 99%, minus 1 byte and minus 100 bytes.

| Format | Result | Output written before the failure |
|---|---|---|
| zip (deflate or zstd) | Always an error ("Could not find EOCD" or an unexpected end), because the central directory sits at the end | **None**: detected before any extraction |
| tar+zstd | Always an error (truncated stream), but only when the reader reaches the cut | **Partial**: 3,927 files at 50%, 7,322 at 99%, 7,387 at the last 1 or 100 bytes |

Both detect it. Tar+zstd detects it only after writing, so it **requires** the
R-10 flow: hash check of the whole archive first, then extract to staging, then swap. That
flow is already in the spec; with it, a partial extract is never applied and
is discarded. Zstd streams here were written without a content checksum
(crate default), so a flipped byte inside a stream is caught by the
archive SHA-256, not by the decoder. Zip checks a CRC per entry on extract.

## Dependencies

All new to `Cargo.lock` (the lock has only `flate2` 1.1.11, `sha2` 0.10.9,
`walkdir` 2.5.0 of the relevant crates). Checked with `cargo deny
check licenses bans sources` using the repo's `deny.toml` on the bench
lock file.

| Crate | Version | License | `deny.toml` |
|---|---|---|---|
| zstd | 0.14.5 | MIT | allowed |
| zstd-safe / zstd-sys | 8.4.0 / 2.2.0+zstd.1.6.0 | MIT OR Apache-2.0 | allowed. Needs a C compiler to build the bundled C library (MSVC, Apple clang on CI) |
| tar | 0.4.46 | MIT OR Apache-2.0 | allowed. Pulls `filetime` and (non-Windows) `xattr`; small |
| zip | 9.9.0 | MIT | allowed only with `default-features = false, features = ["deflate-flate2-zlib-rs","zstd"]`. **The default features pull `bzip2` (`bzip2-1.0.6`) and a `CC0-1.0 OR MIT-0` crate, which `deny.toml` rejects**, plus aes, hmac, ppmd and others |

Dependency weight: tar+zstd adds 3 small crates plus the C zstd library.
Zip with zstd adds `zip` (about 8 crates with minimal features) plus the same C
library, so it is not lighter. Zip deflate alone would need no C code (`flate2`
is already locked).

## Recommendation: tar + zstd, level 3

Add-ons are essentially incompressible and the best level changes the size by
under 1%, so choose the fast, cheap and low-memory option.

- **Save add-ons (create + hash):** about 15 s at L3 (13.3 + 2.0), versus 23 s
  for zip zstd, 30 s for zip deflate L1 and 62 s for zip deflate L6. L1 is
  10 s (8.3 + 2.0) for 25 MB more; L9 (45 s) buys 26 MB and is not worth it.
- **Apply (hash check + extract + swap):** about 37 s (2.0 + 35.4), versus 57
  s for zip. Extract is dominated by creating 35,852 files under Defender, so
  expect the same order for the swap on any format. The swap itself
  (rename) was not measured. Verification of the extracted tree (22 s here)
  is optional extra, not needed once the archive hash matched.
- **Settings publish and apply:** under 0.1 s; any format.
- **Memory:** 9.4 MiB private at L3 create, 5.9 MiB extract, 1.7 MiB hash.
  This is far under the 100 MiB aggregate limit, and zip (23 MiB) fits too.
  L9 uses 21 MiB; do not use zstd long-window or multithreaded modes without
  re-measuring.
- **Dropbox size:** 3.23 GB per add-ons snapshot (86%); the settings archive
  is about 129 KB.
- **Deterministic:** tar+zstd of the same tree gave the same SHA-256 on every run at each level (Account, 3 runs per level); zip archives embed the write time, so the hash differs
  each run for identical content. A stable hash helps "unchanged" detection
  and dedupe in Dropbox.
- **Safety:** needs an engine-side entry guard (above) and mandatory
  hash-then-stage-then-swap. Zip's one advantage (nothing is written for a
  truncated file) is already covered by R-10.

If the orchestrator prefers a no-C-code build, zip with deflate L1 is the fallback
(28 s create, 55 s extract, 6% bigger).

## Storage estimate: retention 3 add-ons + 5 settings

- Add-ons: 3 × 3.23 GB = **about 9.7 GB** (9.0 GiB) at L3. At 100% churn this
  is also the ceiling, because incompressible data does not shrink. With zstd
  L1 it is 9.77 GB; zip deflate L1 is 10.6 GB.
- Settings: 5 × about 129 KB = **about 0.65 MB**.
- Total about **9.7 GB** in the group folder. This excludes Dropbox's own
  deleted-file history and each computer's local 2-state backup (R-04), which
  is on local disk: 2 × about 3.7 GB uncompressed.
- Dropbox upload per Save is about 3.2 GB whenever any add-on changed.
  Whole-archive snapshots do not get Dropbox block dedupe benefits unless the
  tar stream is stable; unchanged files at a stable order would, but a changed file near the front
  can shift later blocks. Not measured.

## Risks the engine must handle

1. Guard every entry on extract (symlink, hardlink, `..`, absolute, drive,
   backslash forms); neither crate does it for you.
2. Extract tar+zstd only into staging, only after the archive hash matches.
3. First read of newly written or newly installed files can be very slow
   (659 s once for the create), probably Defender. Progress and cancel must work
   during Save add-ons; do not assume 15 s.
4. Apply takes about 35 s of file creation, so "Syncing" status, the
   WoW-running block and the swap must tolerate that. Swap speed not measured.
5. Dropbox upload of about 3.2 GB per Save will dominate user-visible time and
   is outside this spike.
6. Keep `zip` out, or pin it to the minimal feature set, so `deny.toml` passes.
7. Not covered: macOS paths, invalid UTF-16 names, archives over the
   largest-file limit, and a concurrently modified source during create.
   Create should detect a file that changes while being archived.

## Decisions made

- Metric: process peak private bytes per operation (one process each), not
  system-wide sampling.
- Zip stored with `large_file(true)` so entries over 4 GiB cannot fail.
  Directory entries were included in both formats.
- Truncation tests used a 500 MB subset (not 3.3 GB) to bound disk writes;
  behaviour is structural and does not depend on size.
- Cold-cache walk not forced (needs admin or reboot); reported as not measured.
- Alternatives not taken: 7-Zip (not installed), zstd multithreading (not
  enabled in the crate defaults), zstd long-window mode.
