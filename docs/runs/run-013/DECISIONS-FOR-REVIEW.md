# Run 013 decisions for owner review

Judgment calls made under D-36. Each lists the choice, the alternatives and
the reason.

## OD-1 (Q13-4): archive format is tar + zstd, level 3

- **Choice:** each snapshot is a `.tar.zst` archive (zstd level 3, streamed).
- **Evidence ([R13-spike](evidence/R13-spike.md)):** on the owner-size
  add-ons (35,852 files, 3.75 GB), tar+zstd L3 made 3.23 GB in 13.3 s and
  extracted in 35.4 s, at under 10 MiB peak memory. zip+zstd took 21.0 s and
  54.7 s (3.33 GB); zip deflate took 60.3 s and 58.0 s (3.30 GB), at about
  23 MiB. Settings are about 129 KB and take under 0.1 s in every format.
- **Alternatives:** zip deflate (opens in Explorer, but 4.5x slower to
  create) and zip+zstd (random access, but slower and not readable by
  Explorer either). zstd level 1 saves 5 s for 25 MB more; level 9 saves
  26 MB for 29 s more.
- **Conditions for the engine:** its own entry guard (tar silently skips `..`
  and creates real symlinks), hash check before extract, staging then swap
  (a truncated tar.zst writes partial output). A first Save on freshly
  copied files may be much slower if Defender scans them; it was observed
  once (659 s against 60 s) and not proven.
- **Storage:** about 9.7 GB per variant in Dropbox with the default 3
  add-ons snapshots. Lowering add-ons retention reduces it.

## OD-2: idle checks poll every 60 s; no file watcher

- **Choice:** the engine walks file sizes and mtimes every 60 s and when WoW
  closes, instead of also reacting to file-watch events (Q13-2 said "plus
  file-watch events").
- **Why:** a walk costs about 0.01 s (0.07 s forced) on the owner-size lab,
  so a watcher adds complexity for at most 60 s of delay on a change that
  only matters after WoW closes. **Check now** forces a walk.
- **Alternative:** add a debounced watcher later if the 60 s delay is felt.

## OD-3: the first Save on freshly written add-ons is slow (open)

- **Observed:** 486–524 s for the 3.75 GB lab right after copying it; 16 s on
  later saves. The engine is not the cause; Defender scanning new files is
  the likely one (not proven).
- **Plan:** R13-app shows real progress during a save; R13-check measures it
  on the dispatch artifact. Reading files in parallel is a possible later
  fix, not part of v0.5.0 unless R13-check shows the normal case is slow.

## OD-4: features dropped with the old engine (v0.5.0)

- **Dropped:** notification on/off toggles and the diagnostics export (both
  lived in the deleted runtime). The Log page and the log file remain.
- **Why:** SPEC v2 does not require them, and rebuilding them would delay
  v0.5.0. Ask if you want either back.

## OD-5: retired required cases are audited

- R13-app retired 140 required cases with the deleted crates. Two of them
  (R-02 variant identity and A-46 unfamiliar-client enrollment) protect
  behaviour SPEC v2 keeps, and the engine copied that code without its
  tests. R13-fix1 restores those tests and checks every other retired case
  against SPEC v2.

## OD-6: "Start a new group" refuses a name that already exists

- **Choice (R13-fix1):** creating a group whose name already exists in the
  Dropbox folder is refused, with a message to join it or pick another name.
- **Alternatives:** join the existing group automatically (could join an
  unrelated group with the same name), or number it ("My add-ons 2", the old
  behaviour, which split two computers into two groups).

## OD-7 (incident, needs your decision): one file written in your app state

- **What happened:** the R13-check verifier ran the v0.5.0 candidate with
  `--help` alone (2026-12-02 03:17 UTC). The candidate ignored `--help`,
  opened "Set up this computer" against your real state folder, and wrote
  `%LOCALAPPDATA%\WoWSync\state\snap-config.json` (792 bytes) from your v0.4.1
  enrollment. The verifier stopped it by PID within about a minute. Your
  v0.4.1 files (`enrollment.json` and the others) were not modified (checked
  by name and time only; contents not read).
- **Left as is:** I did not delete it. v0.4.1 does not use that file. When you
  install v0.5.0 it will be read or rewritten by the upgrade (R13-fix4 makes
  the upgrade write nothing unless it completes).
- **Your choice:** keep it, or delete it yourself before upgrading.
- **Also:** during its tests the verifier filled drive D: to about 150 KB free
  for a short time (around 03:39 UTC), then freed 12.7 GB of its own lab
  files. If Dropbox or WoW reported a disk-full error around then, that was
  the cause. R13-fix4 adds a free-space check before a save.
- **Process fix:** the R13-fix4 packet makes `--help` print and exit, and the
  next verifier is told never to launch the app without every lab flag.

### OD-7 addendum (after R13-fix4)

R13-fix4 found the upgrade bug: v0.5.0 treated `<Dropbox>\WoW Sync` as the
Dropbox root, so it wrote to a doubled path. The incident therefore also
created, in your real Dropbox (by name and size only, 03:17:44 UTC):
`D:\Dropbox\WoW Sync\WoW Sync\My add-ons\v2\computers\lenovofish.json`
(282 bytes). No snapshots were published. Fixed v0.5.0 repairs a doubled
config. **Your choice:** delete `D:\Dropbox\WoW Sync\WoW Sync` (recommended;
it holds only that one status file) and the `snap-config.json`, or leave
them for the repair.

## OD-8 (needs your decision): v0.5.0 release held after R13-fix5

- R13-check2 (independent, on the dispatch artifact) passed G1–G5, the
  upgrade, memory (≤ 50.3 MiB), Quit (0.5–1.9 s during a save or apply) and
  scenarios 1–8. It held the release for H1–H4.
- **H1 and H4 fixed** in R13-fix5 (6741007): a test launch never falls back to
  your real WoW or Dropbox; snapshot names include seconds. Unit-tested only;
  no independent check yet, because all 12 approved launches are used.
- **H2, proposed to accept:** two directory timestamps in your real
  `WoW\Data\config` and `Data\indices` changed during the check window. The
  app has no code that writes under `Data`, and the new times fall before the
  check's baseline listing, which points to Battle.net. Not attributed.
- **H3, proposed to accept:** "check timing is logged only with --dev" could
  not be observed without breaking the "always --dev" safety rule; a unit
  test covers it.
- **Options:** (a) approve one more launch for a short independent re-check of
  H1/H4, then release (recommended); (b) release now as a pre-release;
  (c) hold.
