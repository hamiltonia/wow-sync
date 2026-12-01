# R13-spike: archive format and snapshot cost

Role: implementation, claude-sonnet-5.5. Read [COMMON.md](COMMON.md),
[../PLAN.md](../PLAN.md) and [../SPEC-V2-DRAFT.md](../SPEC-V2-DRAFT.md)
(R-04, R-10, R-14).

## Goal

Measure facts so the orchestrator can pick the snapshot archive format
(D-36, Q13-4) and set performance expectations. **No product code.** A
throwaway measurement program is allowed under
`D:\WoWSyncLab\R13-spike\bench\`, outside the repository.

The only things you commit to your branch are your evidence file and, if
useful, a short script under `docs/runs/run-013/evidence/R13-spike/`.

## Lab

Under `D:\WoWSyncLab\R13-spike\`, make read-only copies (see COMMON.md):

- `src\AddOns`: the owner-size add-ons;
- `src\Account`: the owner-size `WTF\Account`. Exclude `*.bak`, `*.old`,
  `config-cache.wtf`, `bindings-cache.wtf` and `macros-cache.txt` (Q13-1).

Report both trees: file count, folder count, total bytes and the size of
the largest file.

## Candidates

Use Rust crates already in `Cargo.lock` where possible. For anything new,
name the crate, its version, its license and whether `deny.toml` would
allow it.

1. **zip with deflate**, using the `zip` crate, at the default and a fast
   level.
2. **zip with zstd**, using the `zip` crate's zstd feature.
3. **tar + zstd**, using the `tar` and `zstd` crates, at levels 1, 3 and 9.

Optional, as a reference only: 7-Zip from the command line, if installed.

## For each candidate and tree, measure

- **Create:** time, archive size and peak private working set. Archives
  must be streamed: they are never held whole in memory.
- **Hash:** the time to compute SHA-256 of the archive (the publish check).
- **Extract** into an empty staging folder: time and peak memory. Then
  check that the extracted tree matches the source byte for byte; a
  checksum per file is enough.
- **Change check:** the time for a size and mtime walk of each source tree,
  compared with a stored record (the quiet idle check). Measure it cold,
  after the first run, and warm.

Rules for the measurements:

- Run at least 3 times and report the median and the range.
- Use a release build.
- Write to a local disk. Also say which disk holds `D:\WoWSyncLab` and
  whether it is an SSD, if you can tell.
- Note whether Defender real-time scanning is active. Do not change any
  Defender setting.

## Also check

- **Path safety on extract:** for each format's reader, does a crafted
  archive with `..\`, an absolute path or a symlink entry get rejected, or
  does the reader need guarding?
  - Write a tiny crafted archive and test it in the lab only.
  - Never extract anywhere outside `D:\WoWSyncLab\R13-spike\`.
- **Windows long paths and non-ASCII names:** do they round-trip? Make
  synthetic examples.
- **Partial files:** what happens when the reader gets a truncated
  archive? Confirm the failure is detected, and say whether that happens
  before or after any output is written.

## Deliver

`docs/runs/run-013/evidence/R13-spike.md` with:

- the tables;
- a **recommendation** of one format and level, with the reasons:
  - time to Save add-ons, settings publish and apply on owner-size data;
  - Dropbox size;
  - memory;
  - safety;
  - dependency weight;
- the estimated Dropbox storage for retention 3 add-ons + 5 settings;
- any risk the engine must handle.

Stop when that is committed. Reply with the SHA and a 10-line summary.
