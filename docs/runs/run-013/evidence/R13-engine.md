# R13-engine evidence

Worker: R13-engine. Branch `run013/R13-engine`. New crate `crates/wow-sync-snap`
(snapshot engine for SPEC v2). `wow-sync-app`, `-core`, `-runtime` and `-proto`
were not edited; the code needed from them was copied.

## Result

| Check | Result | Environment |
|---|---|---|
| `cargo xtask verify --tier offline` | PASS (fmt, clippy, test, required-cases, deny, markdown-links) | Windows 11, local |
| `cargo xtask verify --tier native` | PASS | Windows 11, local |
| macOS build of `zstd-sys` / `tar` | **Not run** (no macOS machine); `deny.toml` passes and a C compiler is needed, which GitHub macOS runners have | n/a |

## What exists

Modules: `archive` (tar + zstd 3, streamed, own entry guard), `manifest`, `desc`,
`store` (Dropbox layout and listing), `state`, `layout`, `variant` (read-only
observation, guided confirmation), `gate`, `engine` (apply, publish, swap),
`eval` (tick, decision table, status, peer files), `ops` (save, resolve, restore,
undo, prune, history), `service` (worker thread, `stop(timeout)`), `setup`
(enroll, join, add variant, change folders, switch group, remove computer, v0.4
migration, remove v0.4 data), `status`, `bpsv`, `discover`.

Dropbox layout: `<Dropbox>\WoW Sync\<group>\v2\<variant>\{addons,settings}\<id>.tar.zst`
plus `<id>.json` (the description is written last and makes a snapshot visible),
and `v2\computers\<key>.json` / `<key>.removed.json`. v0.4 data (`<Dropbox>\WoWSync`)
is never modified except by the explicit `remove_v04_data`.

## Decisions (with alternatives)

1. **Poll plus a 60 s size/mtime walk, no file-watch crate.** Alternative: a
   watcher crate (new dependency, platform differences, missed events on Dropbox
   placeholders). The walk costs about 70 ms at owner size.
2. **Apply = verify hash, extract to `<variant>\.wowsync\staging-<op>`, carry the
   excluded settings files over from live, re-check cancel and that WoW is
   closed, swap live to `.wowsync\backups`, update bases and manifests; keep the
   last two backups.** Alternative: extract in place (a failure leaves a half
   folder). Staging never changes a live folder on failure (tested).
3. **Settings are walked while WoW runs** (so "unsaved settings" is known), but
   publishing and applying need WoW closed.
4. **"Bad archive" memo keyed by `archive|size|mtime`.** A re-delivered file is
   checked again; a damaged one is not re-hashed every poll. Alternative: key on
   id only (a re-uploaded good file would stay ignored).
5. **Failure back-off 5 min** or until the listing or WoW state changes or
   `check_now`. Alternative: retry every poll (log spam, repeated 3 GB hashing).
6. **Retention** keeps current snapshots, `restored_over`, unresolved conflict
   copies with their `conflict_with`, and add-ons linked from kept settings.
   Minimum retention 1 is refused (`RetentionTooLow`).
7. **Removed computers** write `<key>.removed.json`. A removed computer keeps its
   history, cannot publish until re-enrolled, and a stale computer (3 h without a
   heartbeat) is shown stale and never "current".
8. **v0.4 migration reads `enrollment.json` / `computer.json` leniently** as plain
   JSON values, never executes anything from them, writes only
   `snap-config.json`, and never touches v0.4 files.
9. **Quiet check writes nothing**; the status file is written on change plus an
   hourly heartbeat.
10. **Peer files carry the product per variant** so a join with a different
    product is refused (`group_products`).
11. **Guided confirmation** is required for any variant that is not a known
    profile (only product `wowf` in `_forever_` is known).

## Measurements

Owner-size lab: copy of the real `_forever_` add-ons (35,852 files, 3,746,522,953
bytes) and `WTF\Account` (2.0 MB), copied with `robocopy /E` into
`D:\WoWSyncLab\R13-engine\`; the source was only read. Release build,
`examples/snap_lab.rs`, two engines and one lab "Dropbox" on `D:` (SSD).
Windows Defender real-time protection ON. Peak = process private bytes sampled
every 10 ms. Logs: `D:\WoWSyncLab\R13-engine-run{1,2,4,5}.log` (not committed).

| Operation | Time | Peak private |
|---|---|---|
| First look (walk 35,852 files) | 0.07-0.09 s | 8 MiB |
| Save add-ons, **files just written (cold)** | **486-524 s** (4 runs) | 17 MiB |
| Save add-ons again, files already read once (warm) | **16.2 s** | 17 MiB |
| Archive size | 3,230,727,381 bytes (86 % of the folder) | |
| Settings publish | 0.08 s | 12-16 MiB |
| Full apply on the other computer (add-ons + settings) | 50-54 s | 13-15 MiB |
| Second full apply (replaces add-ons) | 51 s | 15 MiB |
| Quiet check (`tick`, nothing changed) | 0.010-0.013 s | 2-5 MiB |
| Forced quiet check (`check_now` + `tick`) | 0.063-0.084 s | 10-17 MiB |

Memory stays far below the 100 MiB budget (A-23).

**Cold save is slow; I have not fixed it.** The same code takes 16 s when the
files have been read before and about 8.5 minutes on a folder that was written
minutes earlier (progress runs at about 1 MB/s on small files and speeds up on
large ones). The cause is outside the engine, most likely Defender scanning files
on first open after being written; I did not prove that. A real owner folder is
normally not freshly written, but a first Save right after an add-on update may
be slow. `archive::create` alone (profiled separately, since removed) took 16.7 s,
so the engine overhead around it is small. Possible follow-up: read files from
several threads.

Service stop time idle and busy is covered by test
`snap_service_runs_checks_in_the_background_and_stops_quickly_when_idle` (idle);
stopping during a 3 GB operation was not measured.

## Tests

Offline (all in `tests/required-cases.toml`, section `R13-engine`):

- Unit, `archive`: unsafe-name guard, create fails when a file changes while
  saving, settings extract skips excluded names, round trip and determinism,
  truncated archive, links / traversal / surplus entries rejected.
- `tests/snap_scenarios.rs` (SPEC §4 scenarios 1-8): save add-ons then peer
  applies both kinds; settings publish when WoW closes; keep Mine / Theirs
  conflict (offline conflict keeps both and asks); restore reaches an offline
  peer; offline peer holding a bad release is pulled back; unsaved add-ons
  prompt before replacing, Save Mine; nothing applied while WoW runs; partial
  archive, wrong hash, missing description ignored until complete; v0.4 upgrade.
- `tests/snap_safety.rs`: failed extract leaves live folders unchanged; WoW
  starting just before the swap leaves live unchanged; prune keeps linked
  add-ons and conflict snapshots; undo last sync and undo restore; quiet check
  changes nothing; settings exclusions and `Config.wtf` never synced; retention
  minimum; save refused while WoW runs; clean save after a peer save and the
  superseded text; unfamiliar version needs confirmation, product mismatch
  refused; duplicate computer name refused; removed computer keeps history and
  cannot publish until re-enrolled; unused computer shown stale; service runs in
  the background and stops quickly.

Native (Windows): `snap_native_running_fake_client_blocks_apply_until_it_exits`
opens an engine with `SystemGate` and a `FakeClient`; apply and save are refused
(`WowRunning`) and nothing is applied until the client exits.

Unit tests named like core's (`bpsv::tests`, `variant::tests`) are not listed in
required cases because their names collide with core's.

## Not done / open

- macOS build of the new dependencies was not run here.
- Cold-file Save speed (above).
- Stop time during a long operation not measured.
- Not tested: real Dropbox placeholders / sync timing; a real WoW process.
- `Setup::remove_v04_data` deletes `<Dropbox>\WoWSync` only after checking the
  `groups` folder exists; no GUI confirmation is in this crate (app's job).
