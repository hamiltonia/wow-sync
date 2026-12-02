# R13-check — independent v0.5.0 artifact verification

## Result

**Do not release this candidate.** Functional checks found major failures; some
measurement/safety evidence is incomplete. An author's tests were not treated as
independent evidence.

Verifier: R13-check, assigned verification role (policy: gpt-6.1-sol), no
delegation. The worker cannot independently introspect the harness's model
selection. Worktree `D:\GitHub\wow-sync.worktrees\R13-check`, branch
`run013/R13-check`, starting at `d42df6a`. Authority: D-36, the run-013 plan and
packet, SPEC/ACCEPTANCE v2.

## Artifact, environment and procedure

- Candidate: **only** Actions release-dispatch run **46799943743**, successful,
  commit **5af8840769e487773af2bc1025a8d9acb99fa55d**,
  artifact `wow-sync-0.5.0-windows-x64`.
- Download command:
  `gh run download 46799943743 -R hamiltonia/wow-sync -n wow-sync-0.5.0-windows-x64 -D D:\WoWSyncLab\R13-check\candidate`.
- Candidate ZIP SHA-256:
  `7f5491a9025f71fbc2a6c772cc0a5ff23a2894a3343533a1623c0e7dab89fd60`,
  matching the downloaded checksum. ZIP: 6,139,678 bytes; EXE: 14,976,000 bytes.
- Comparison: `gh release download v0.4.1 -R hamiltonia/wow-sync -D D:\WoWSyncLab\R13-check\v041`.
  ZIP SHA-256:
  `70ff65a56f7b9eb749af941cfd1850382f9dce348c91337e3721d5589b8d3f27`,
  matching its checksum. No local app build was used.
- Windows x64, kernel `10.0.26300`, display version `26H2`, build
  `26300.9974`; Intel i7-13700HX, 24 logical processors, 63.68 GiB usable
  physical RAM (native GlobalMemoryStatusEx). This is not evidence
  for other Windows builds/architectures or macOS.
- Local shared-folder simulation, **not real independent Dropbox replicas or
  real-provider/cloud-placeholder evidence**. A and B shared the lab `Dropbox`;
  OA/OB shared `OwnerDropbox`; U used `UpgradeDropbox`; the baseline V/VB
  shared `CompareDropbox`. All were below `D:\WoWSyncLab\R13-check`.
- GUI interaction used Windows UI Automation Invoke/Toggle patterns, actual
  native tray context menus and mouse clicks. Screenshots captured rendered
  app windows, not reconstructed UI. Initial foreground/screen-capture attempts
  were unreliable; the later named captures and app action logs establish the
  interactions. An invocation of an offscreen control was not counted as success.
- Except for the initial unsafe `--help` launch described under G1, launches
  explicitly supplied `--dev --install --state --provider`, with every path
  below the lab; also `--name`, and occasionally `--start-hidden`.
  The parser accepts `--folder`, `--theme`, `--page`, `--zoom`,
  `--hide-after-secs`; **`--help` does not print help or exit**.
- Owner-size data was copied read-only with `robocopy /E /R:0 /W:0`, never
  `/MIR`: AddOns 35,852 files, **3,746,522,953 bytes**, 112 top-level folders;
  Account 162 files, about 1.92 MiB before exclusions. No imported Lua/CMD was
  executed. Candidate settings contained 109 included files before a synthetic
  settings probe was added.
- Raw evidence remains local: `launches.txt`, `pids.txt`, `observations.txt`,
  `screens\*.png`, each state folder's `logs\wow-sync.log`, `memory.csv`,
  `hidden-idle.csv`, `idle.csv`, `gpu.csv`, `owner-archives.csv`,
  `owner-provider-before-teardown.csv`, `defect-preserve\*.json`,
  `play-close.txt`, and the quit/metadata CSV/TXT files in the lab. No owner
  settings/add-on contents or private account names are committed here.

## Per-packet results

| Item | Status | Observed result |
|---|---|---|
| 1 — SPEC scenarios 1–8 | PASS | Canonical two-computer GUI paths completed: save/apply, automatic settings after play, settings conflict, restore with an offline peer, unsaved-add-ons choice, game-running block, truncated delivery, authentic v0.4.1 upgrade. The additional preservation/pruning failure is G5/item 11, not a passed edge case. |
| 2 — Performance/comparison | BLOCKED | Save, settings publish and full apply were measured below; the candidate emits no quiet-check completion/duration, so an actual quiet-check runtime could not be obtained from its log without instrumentation or a different binary. Baseline comparison details below. |
| 3 — Hidden memory/idle CPU | PASS | Sampled private resident memory stayed below 100 MiB: owner-size save/quit runs peaked at 49.23 MiB; GUI-hidden idle 35.680–35.688 MiB. Hidden-idle CPU 0.866% of one core, 0.0361% of the 24-core host. Sampling/working-set/GPU limitations below. |
| 4 — Ten-minute idle | PASS | 121 headline samples over 601.911 seconds: one unchanged headline (`Up to date`) and one unchanged last log line; no tray-update events or INFO idle-check lines. This is sampled UI plus tray-change logs, not continuous video/pixel monitoring. |
| 5 — Retention/file count | FAIL | With conflicts resolved, defaults still held 13 archives and 22 descriptions, plus 2 status files, rather than the plan's 8 archives/8 descriptions/2 statuses. Aged pruning and explicit 1/1 retention did converge; conflict/link protection was visible. G2. |
| 6 — Upgrade | PASS | v0.4.1 release EXE created U's enrollment through all six setup steps. Candidate reused group `My add-ons`, name U, product wowf/folder `_forever_` without setup; showed the exact `No snapshot yet` instruction. All 7 legacy files retained identical path/length/mtime until explicit removal. |
| 7 — Undo | PASS | B's Undo last sync restored its unsaved local add-on bytes; restore and Undo restore both converged across A/B, including B returning offline. Confirmation text and resulting synthetic file contents were checked. |
| 8 — Quit | FAIL | Idle window quit logged a 10 ms engine stop; actual idle tray quit exited in 213 ms. Busy window and busy tray displayed safe-stop consent, but both hung after confirmation until the verifier force-stopped only their owned PIDs. G4. |
| 9 — No writes outside lab | FAIL | Initial bare `--help` unexpectedly launched normal setup using owner state; a metadata-only observation shows the owner diagnostic log modified at 03:17:45Z. The before-listing was taken afterwards and cannot prove isolation for the whole run. No owner files were read to diagnose or undo this. G1. |
| 10 — A-17/A-25 | FAIL | Unresolved conflict and linked snapshots survived pruning with visible explanations, then returned to 1/1 after resolution/aging/new publish. A-25 fails: raw-ID diagnostic Log replaces a human-readable Activity flow; recovery can direct the user to a nonexistent action (G3/G6). Controlled isolated low-storage/recovery verification remains BLOCKED; see the unplanned disk-full incident below. |
| 11 — F10/F12/A-14 screens | FAIL | F10 confirmation named the full folder, `My add-ons (2.1 KB)`, the v0.4.1 stop-syncing warning and irreversibility; Cancel preserved it, explicit removal deleted only the lab legacy folder. Settings showed `.wowsync` size (`302 B now`). Positive A-14 guidance was a Log sentence, not a persistent banner; the pruned-old-link variant failed (G5). |
| 12 — Empty Account/F2 | PASS | B's Account was moved to a lab holding folder and replaced with an empty directory. GUI showed `Problem: Your settings folder is missing or nearly empty (0 files, it had 1), so it was not shared...`; settings descriptions remained **1 before / 1 after**. Original lab data was restored. The offered next action is defective (G3). |

## Functional observations (UTC, 2026-12-02)

1. **Save/apply:** initial A/B headline:
   `No snapshot yet — press Save add-ons on the computer whose add-ons are right`.
   Save consent: `Save the World of Warcraft: Forever (wowf) add-ons on this
   computer as the group's snapshot? Every computer in the group will follow
   it. Your settings are saved with it.` A saved at 03:20:49; B applied at
   03:20:52. Both reached `Up to date`, with origin/computer/time/size/file
   counts in Overview. Later changes were mirrored and actual synthetic bytes
   compared, not merely inferred from the headline.
2. **Automatic play-session settings:** a copied Windows `ping.exe`, named
   `Wow.exe` inside B's lab variant, was the stand-in (same mechanism as the
   native fixture). Repeated settings writes during a final controlled session
   produced **zero new descriptions**. Its owned PID 5480 stopped at
   03:47:19.334; B logged the new settings at 03:47:23, without Check now.
   A's synthetic file contained `after-play-final`. Earlier, while the
   stand-in ran, a new A save produced `Waiting for WoW to close` and B's
   old add-on bytes remained intact. They applied after it stopped.
   No real WoW/updater was started, stopped or injected into.
3. **Offline settings conflict:** B at 03:23:20 showed `Needs your choice`,
   `Choose which settings to keep`, and the two choices
   `Keep the group's settings — saved by A ...` /
   `Keep this computer's settings — saved by B ...`.
   UIA ToggleState was Off for A and On for the newer B copy. Neither was
   merged. `Apply this choice` preserved both history entries and converged
   both files to the chosen B value.
4. **Unsaved add-ons:** `Needs your choice`, with
   `This computer's add-ons were never saved` and buttons
   `Use the shared add-ons` / `Save this computer's add-ons`.
   The former applied A's bytes; Undo recovered B's replaced bytes.
   A later save prompted again; choosing B's add-ons saved them group-wide.
5. **Restore/offline peer:** B quit, A restored B's older settings point at
   03:28:49. The sheet explained every computer would follow and the restore
   could be undone. B restarted at 03:28:53 and followed the restored
   add-ons, not its formerly current newer bytes. `Undo restore` on B then
   confirmed `Every computer follows the add-ons that were current before
   it`; both computers returned to the pre-restore bytes.
6. **Half delivery:** B was offline for A's next save. A complete copy of the
   newest lab add-ons archive was retained in `delivery`, then the provider
   copy was truncated to half its length, leaving its description intact.
   B restarted with `Waiting for Dropbox` and its old bytes unchanged.
   Replacing that file with the full copy and pressing Check now applied it;
   B's synthetic file became `desktop v6 partial delivery`. No fallback
   success or accidental deletion was observed.
7. **Successful preservation case:** at 03:22:46 B's log recorded:
   `Your unshared settings were shared before the new add-ons were applied.
   To get them back later, restore that settings snapshot from History.`
   A preserved settings description linked to the old add-ons was present.
   This is a Log instruction; it is not evidence of a persistent banner or
   notification. A later old-link-pruned case is **not** successful (G5).

Screens include `scenario6-waiting-real`, `settings-conflict`,
`unsaved-addons-prompt`, `unsaved-mine-done`, `undo-done`,
`restore-confirm`, `offline-peer-followed-restore`, `undo-restore-done`,
`partial-waiting`, `partial-complete-applied`, `upgraded-no-snapshot`,
`actual-v04-removal-confirm`, `retention-settings`,
`empty-account-problem`, and the busy-quit captures.

## Measurements

Log timestamps in the candidate have one-second resolution, not subsecond
operation durations. Numbers derived from their difference are labelled as
such; the UI action timestamp is not an engine-internal timing probe.

| Operation | Candidate, release artifact | v0.4.1 release artifact |
|---|---|---|
| First owner-size add-ons save/publish | 03:24:57–03:31:06 = **369 s**; add-ons archive **3,230,727,381 bytes**; settings archive **128,633 bytes** | Full publish 03:41:52–03:43:17; log **85,147 ms** total pass / **84,915 ms** publish. 113 folders, 35,853 files, 3,746,523,001 input bytes (includes a later 48-byte synthetic probe). |
| Warm changed save | **17 s** (03:34:11–03:34:28), then **15 s** and **14 s**; one tiny synthetic add-on probe added/changed; 113 folders/35,853 files. Identical unchanged Save is refused rather than re-archived. | No manual whole-snapshot operation; full publish above is the nearest equivalent. |
| Settings publish | Check now at 03:32:46; `Shared settings: 110 files, 1.3 MB` at 03:32:47; **128,736-byte** archive. About one second action-to-log, not a measured subsecond engine duration. | GUI Share settings accepted at 03:45:22, **377 ms** for the consent/configuration command; GUI said V shares settings. **No separately attributable settings-publication duration was logged**. This command timing is not claimed as transfer timing or a like-for-like whole-Account comparison. |
| Full apply | Verify began 03:31:09; unpacking 03:31:12; add-ons + settings finished 03:32:02 = **53 s** end-to-end / **50 s** from unpacking. OB had exactly **35,852 files / 3,746,522,953 bytes** afterwards. | Install began 03:43:37, finished installing 03:50:13 (**396 s**); whole pass completed 03:50:28, **411,060 ms** (summary **411,090 ms**). VB ended with **35,853 files / 3,746,523,001 bytes**, matching source including the 48-byte probe. |
| Quiet check | **BLOCKED:** no completion/duration in candidate logs. No invented timing from button responsiveness. | Forced Sync now: `nothing changed ... 434 ms`, 03:45:06. |

The first candidate run was on recently copied files. A read-only v0.4.1 setup
inspection overlapped its final portion (03:29:38–03:31:05, **87,183 ms**).
Consequently this is **not an isolated cold-cache benchmark**. Warm saves and
the baseline are separately labelled; do not interpret their ratio as a
controlled compression-speed comparison. The v0.4.1 model is per-file/per-addon
and is not byte-for-byte equivalent to v2's whole-folder snapshot.
The baseline provider held **35,641 files / 3,728,442,525 bytes** at the
post-publish inventory, versus the candidate's archive-plus-description
layout. This is a whole-provider point measurement, not an archive size.
After the settings-consent run and subsequent quiet cycles, its final inventory
was **35,707 files / 3,728,574,980 bytes**. That difference is not substituted
for an attributable settings-publish duration.

Private resident = Windows `Process\Working Set - Private`, correlated with
`Process\ID Process`, not Private Bytes. Main sampling was approximately every
5.2 seconds; it can miss shorter peaks. Per-instance measurements count its
product process; simultaneously simulated computers are not represented as one
computer. No product helper offload was used.

- First owner save: maximum sampled private resident **48.52 MiB**; across
  later owner-size save/quit instances, **49.23 MiB**. First-save Private
  Bytes peaked at **114.05 MiB**, total Working Set at **86.54 MiB**; the
  later quit run reached **119.46 MiB Private Bytes**. These distinct measures
  are retained in `memory.csv`, not substituted for private resident memory.
- v0.4.1 post-publish/post-apply **window-open point**: V **65.50 MiB**,
  VB **63.10 MiB** private resident. This is not an idle-hidden/peak comparison.
- After actual GUI **Hide window**, U's handle was hidden (0 MainWindowHandle).
  Twelve samples over **55.910 s**: **35.680–35.688 MiB** private resident;
  CPU delta **0.484375 s**, **0.866% of one core**, **0.0361%** of this host.
- GPU sample, reported separately: zero dedicated bytes; shared allocation
  OA **40,984,576 bytes**, A **41,254,912**, U **41,177,088**,
  OB **33,370,112**. These are point samples, not GPU peaks.
- U's idle soak: **121 samples / 601.911 s**, one identical headline and last
  log line throughout. No hashing instrumentation was available.

## Findings

### G1 — major — verifier isolation incident: bare `--help` launched normal setup

The first help probe used `--help` alone. It neither returned help nor exited:
owned PID **2404** opened `Set up this computer - WoW Sync` using default
state. It was terminated by that PID immediately upon diagnosis. The only
subsequent inspection of owner state was allowed **metadata**, not contents:
the diagnostic log's LastWriteTimeUtc was **03:17:45.0584233Z**.

This was a verifier procedural breach of the all-flags rule, not evidence that
properly scoped launches escape their paths. It invalidates the whole-run
no-writes gate. The before listing was taken only after the incident; no claim
of a pristine pre-launch comparison is made. Nothing was deleted/rewritten in
owner state to hide or repair it. A later help probe with all lab flags
likewise launched the GUI, confirming help is unsupported. Future probes must
be scoped even when asking for help.

### G2 — major — recent snapshots exceed the retention/file-count gate without explaining the grace

With the earlier settings conflict resolved, defaults 3/5 still held **6 add-ons
archives + 7 settings archives**, **8 + 14 descriptions**, and **2 computer
status files**: **37 files**, versus the plan's nominal 18. Lowering retention
to 1/1 did not immediately prune them. History explained linked add-ons, but
not why all the excess recent settings remained.

To exercise eventual pruning without waiting an hour, only synthetic
description filesystem mtimes were aged two hours (snapshot ids/content were
not altered), followed by an actual new publication. Pruning then converged.
With a new unresolved conflict, **1 add-ons + 2 settings** archives survived,
with `waiting for a choice` and `kept because settings link to it` visible.
After resolution, aging and another publication, it returned to **1 + 1**.
This proves protection/eventual pruning, not the specified immediate default
bound. The one-hour new-description grace needs an explicit bounded/explained
exception or a changed approved gate.

### G3 — major — empty-settings recovery directs the user to an absent action

Item 12 correctly blocked publication but said:
`Use "Apply the group's state" to bring your settings back.`
Overview/UIA exposed only Save add-ons and Undo last sync, not that action.
The verifier restored the **lab** directory to continue; that terminal repair
is not a passed GUI recovery flow. Screenshot: `empty-account-problem.png`.
This also fails A-25's usable next-action obligation.

### G4 — major — confirming Quit during a save leaves the application stuck

Reproduced from both entry points:

- Window PID **2472**: save 03:35:54, Quit 03:35:55, **Quit when safe**
  03:35:56. At 03:37:43 it still displayed
  `Stopping safely, then WoW Sync closes.` with frozen progress
  **9,409/35,853 files / 680.5 MiB**. Force-stopped at approximately
  03:37:44, after **108 s**. Restart reported cleanup of an unfinished upload.
- Actual native tray PID **37916**: log `tray: Quit` 03:40:23, confirm
  03:40:24. Still stuck at 03:41:50 with progress
  **8,973/35,853 files / 468.8 MiB**, then force-stopped after **86 s**.

Before confirmation, both sheets said
`Quit now stops it safely first; the next start picks it up again.`
The idle tray/window cases did exit. The first, earlier window quit request
was intentionally distinguished: its save finished before confirmation, so
that did **not** prove busy shutdown.

### G5 — major — after pruning the old link, unshared settings are relinked to the new add-ons and beat the save

Supported 1/1 retention, with old descriptions aged to exercise the expired
grace, had pruned B's old linked add-ons. B was offline, with its old add-ons
and a new synthetic local settings value `preserve-unshared-B`. A changed
add-ons and saved its different settings. On B's return:

1. 03:41:31: GUI said `Your settings changed, but the add-ons they go with are
   no longer kept, so they were not shared.`
2. The same start logged application of A's new add-ons **4a35** anyway.
3. 03:41:36: B published its **old-add-ons settings** as normal snapshot
   **ae33**, **linked to new add-ons 4a35**, and became `Up to date`.
4. A subsequently contained B's `preserve-unshared-B` value. A's newly saved
   settings **59c3** did not win. There was no preserved snapshot linked to
   the old add-ons and no corrective choice.

The local bytes were not lost, but their provenance/link was changed and the
intentional save lost, violating R-07/R-08/A-14. Synthetic descriptions are
retained in `defect-preserve`; screenshots
`preserved-settings-visible-ui` / `preservation-after-prune-final` and both
app logs retain the sequence. Do not mark the earlier positive A-14 case as
covering this failure.

### G6 — major — A-25 audit workflow depends on raw diagnostic identifiers

The available page is **Log**, not a human-readable Activity history of saves,
choices, backups and failures. It shows entries such as `act ResolveSettings`,
`Shared settings ... snapshot eec7`, `Applied settings snapshot 00ce from B`,
and `Removed 3 old snapshots ...`. History lists computer, relative time,
size, file count and some status notes, but not a mapping for those internal
ids or a specific linked-add-ons identity per settings row. A fresh verifier
cannot correlate the preserved-settings instruction or every recovery event
to a uniquely identifiable restore point without those ids/external metadata.
Screens: `activity-log-observed`, `history-before-restore`,
`protected-history`. G3 is a concrete unusable next action in this flow.

## Limits, incidents and cleanup

- During repeated owner-size quit tests, recent unpruned archives plus a failed
  upload unexpectedly exhausted **the shared D: volume**, reaching about
  **155,648 bytes free** at 03:39. The app logged
  `There is not enough space on the disk. (os error 112)` and did not publish
  that failed save; its headline then changed from Problem to unsaved add-ons.
  The verifier stopped only its own process and immediately removed only its
  own measured lab provider archives, recovering over 12 GB. This was an
  unsafe test-resource incident, **not** a deliberately isolated quota test or
  complete A-17 recovery proof. No destructive pruning of owner data was
  requested. Remaining protected contents were not inspected.
- No local product build was launched. Both COMMON commands were attempted
  from this worktree: `cargo xtask verify --tier offline` and
  `cargo xtask verify --tier native`, with `CARGO_HOME`/`CARGO_TARGET_DIR`
  under the lab and `CARGO_NET_OFFLINE=true` to prevent an unbounded dependency
  fetch/build on this shared, recently exhausted volume. Both exited **101**
  before test execution: the pinned `gpui` Git dependency was not present in
  the isolated cache (`can't checkout ... you are in the offline mode`).
  They are **BLOCKED prerequisites, not passed or failing behavioral tests**.
  Logs are in `logs\verify-{offline,native}.log`. No shared/default target or
  cache was reused/written. Artifact-only GUI results do not replace the
  source verify/CI gates.
- The allowed owner metadata comparison covered the four protected roots and
  their immediate child directories, **27 entries before / 27 after**. It was
  deliberately not a recursive content read or proof against in-place file
  writes. One directory changed: `D:\Dropbox\.dropbox.cache`, from
  **03:15:16Z to 03:45:22Z**. This is **unattributed** on a shared host running
  Dropbox; no contents were opened and no assertion is made that the app
  caused it, or that protected data stayed wholly unchanged. G1 independently
  invalidates the run's isolation gate.
- All started app/stand-in processes were stopped, using only owned PIDs;
  final enumeration found **zero processes running from this lab**. The four
  bounded background copy/measurement commands completed with exit 0.
  Bulk provider data and already-measured OB/VB installation copies were
  removed only inside the lab after their processes stopped. The OA data copy,
  downloaded artifacts, scripts, synthetic fixtures, logs and measurements
  remain for reproduction. Free D: space after cleanup was
  **12,707,110,912 bytes**.
- Only this evidence document is changed in the worktree. The main working
  tree check, `git -C D:\GitHub\wow-sync status --short`, returned empty output;
  the completion handoff repeats that check after committing.
- Decisions: use local shared folders and a copied-ping stand-in, clearly
  distinguished from real Dropbox/WoW; age only lab description mtimes to
  exercise expiration; use a short synthetic probe for changed warm saves;
  report unmeasurable quiet timing as BLOCKED rather than infer it from UI
  responsiveness. No product code/test/CI files were changed.
