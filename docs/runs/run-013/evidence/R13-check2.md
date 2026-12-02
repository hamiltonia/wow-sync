# R13-check2 — independent dispatch-artifact verification

## Recommendation

**HOLD: this is not an all-green release verification.** The functional smoke,
retention, cancellation, preservation, upgrade and memory checks below worked.
History names remain ambiguous for same-minute saves (H4). Isolation evidence
also has two important qualifications (H1/H2), and the non-dev negative half
of item 5 was not authorized by the mandatory launch rule (H3).

Verifier: R13-check2, independent verification worker, no delegation and no
product/test/build/CI changes. Assigned role/model: verification/gpt-6.1-sol;
the worker cannot independently introspect the harness's actual model selection.
Authority: D-36, run-013 PLAN/COMMON/R13-check2 packets, SPEC/ACCEPTANCE v2.
Read the preceding R13-check findings, fix3/fix4 evidence and OD-7 addendum.
Worktree `D:\GitHub\wow-sync.worktrees\R13-check2`, branch `run013/R13-check2`,
base `f5a6346bb118c48b670376f6c1bb621d84143cac`.

## Candidate and method

- Only candidate: successful release-dispatch Actions run **46810202185**,
  event `workflow_dispatch`, commit
  `f5a6346bb118c48b670376f6c1bb621d84143cac`,
  artifact `wow-sync-0.5.0-windows-x64`.
- Download:
  `gh run download 46810202185 -R hamiltonia/wow-sync -n wow-sync-0.5.0-windows-x64 -D C:\WoWSyncLab\R13-check2\candidate`.
- ZIP: 6,170,894 bytes, SHA-256
  `4d339a1ae95f487249c7a051361da17d666868523f6d618a8aef405716074b35`,
  matching its downloaded checksum.
  EXE: 15,062,528 bytes, SHA-256
  `2d8b5c17f161691558d252f71133dda4811e0462164b2ae91990e37508856a80`.
- Upgrade source:
  `gh release download v0.4.1 -R hamiltonia/wow-sync -D C:\WoWSyncLab\R13-check2\v041`.
  ZIP SHA-256
  `70ff65a56f7b9eb749af941cfd1850382f9dce348c91337e3721d5589b8d3f27`,
  matching its checksum. No locally built app was used.
- Native Windows x64, build 26300, Intel i7-13700HX, 24 logical processors.
  No macOS, ARM64 or real independent Dropbox-replica claim.
- All fixtures, shared folders, scripts and measurements were below
  `C:\WoWSyncLab\R13-check2`. A/B and PreserveA/PreserveB represented separate
  computers against local shared-folder simulations, **not real Dropbox**.
- Every app launch, including help/version and v0.4.1, used the checked
  launcher in `tools.ps1`: `--dev --install "<lab>\...\WoW" --state
  "<lab>\...\state" --provider "<lab>\..." --name <label>`.
  Some also used `--zoom 0.75`. `launches.txt` records every complete command.
  No bare help/version invocation occurred.
- Actual GPUI controls were invoked through Windows UI Automation; tray Quit
  used actual native overflow icons, mouse right-click and native menu invocation.
  PNGs are screen captures of rendered app windows. Source reads informed
  safe fixture construction; source assertions were not counted as execution.
- Times below are UTC, 2026-12-02. Local snapshot display time was UTC−8.

## Checklist result

| Item | Status | Result |
|---|---|---|
| 1 — G1–G6 | **FAIL overall** | G1–G5 observed fixes pass within the scopes below. G6 has readable names now, but same-minute points still require internal ids to distinguish/correlate (H4). |
| 2 — fix3 screens | **PASS, screen scope** | Both lost-settings actions worked with their confirmation/feedback; the recovered-folder warning rendered. Recovery folder was seeded, not produced by a real crash in this check. |
| 3 — v0.4.1 upgrade | **PASS, mandated dev launches** | Authentic release-created real-shaped enrollment migrated without setup; group/name/variant kept; correct root/status path; seven legacy files unchanged. Doubled-config fixture repaired. Non-dev startup branch was not executed. |
| 4 — free-space refusal | **PASS, save preflight** | A sparse synthetic input exceeded genuinely available C: capacity; Save refused before any archive/description/staging write. No disk was filled. |
| 5 — quiet check | **BLOCKED in part** | Ten-minute headline/tray-log check passed; dev timing observed. Absence of timing without `--dev` could not be executed without violating the launch rule (H3). |
| 6 — memory | **PASS, sampled Windows x64** | Maximum observed private resident 50.320 MiB across owner-size save runs; hidden post-apply idle 35.039–47.172 MiB. No product helpers observed. |
| 7 — scenarios 1–8 smoke | **PASS** | One GUI pass of each, using synthetic data and a lab process stand-in; details below. Not a substitute for the full acceptance/provider/platform matrix. |
| 8 — no writes outside lab | **BLOCKED / equality gate not met** | Owner state and Dropbox listings identical; two real WoW directory mtimes differed. Attribution is unknown; no unchanged-protected-world claim (H2). |

## Item 1: G1–G6

### G1 — PASS: help/version exit without lab state

The fully scoped Help/Version launches exited before the launcher's 1.5-second
startup wait. Output began `WoW Sync - keeps World of Warcraft add-ons and settings
the same on your computers.` / `WoW Sync 0.5.0`. Both lab state directories
contained **zero entries**. Raw output: `Help-stdout.txt`, `Version-stdout.txt`.
This does not repeat the preceding verifier's unsafe bare invocation.

### G2 — PASS: immediate retention and explained exceptions

Retention fixture: one computer, one variant, distinct synthetic bytes in seven
successive add-ons/settings saves. No artificial timestamp aging or edits to
snapshot descriptions were used.

| Point | Expected | Actual |
|---|---|---|
| Defaults 3/5 after seven paired saves | 5 add-ons + 5 settings, because five retained settings link five different add-ons; two add-ons are visible link exceptions | 5 + 5 archives and 5 + 5 descriptions, plus 1 computer status = **21 files** |
| Three further settings-only publications on latest add-ons | 3 + 5 archives/descriptions, 1 status = **17 files** | **3/5 archives, 3/5 descriptions, 1 status = 17** |
| Settings GUI lowered to 1 add-ons / 2 settings | 1 + 2 archives/descriptions, 1 status = **7 files**, immediately | **1/2 archives, 1/2 descriptions, 1 status = 7** |

History showed `kept because settings link to it` and
`kept: settings that are kept go with it` on the two excess add-ons.
After lowering, feedback was `Keeping 1 add-on and 2 settings snapshots.`
No unexplained recent-description grace overshoot occurred in this fixture.
Evidence: `retention-default-links.png`, `retention-default-counts.txt`,
`retention-lowered.png`, `retention-lowered-counts.txt`,
`Retention\state\logs\wow-sync.log`.

Other labs deliberately contain restores, conflicts or preserved orphan settings;
their counts are not silently substituted for this controlled retention result.
For example PreserveA's 1/1 target retained one extra preserved settings
archive/description, visibly explained by its missing old add-ons link.

### G3 — PASS for reproduced recovery messages/actions

Emptying Screens' Account produced the headline:
`Problem: Your settings folder is missing or nearly empty (0 files here, it had 1),
so it was not shared. Choose Apply the group's settings to bring yours back, or
Share this computer's settings as they are to remove those files for every computer.`

The same Overview card exposed both exactly named buttons, and both worked
(item 2). The settings-conflict and unsaved-add-ons prompts also exposed their
named actions (item 7). This is execution of those previously broken messages,
not an exhaustive assertion about every possible product message.

### G4 — PASS: busy window/tray Quit no longer hangs

Owner-size copy used only `robocopy /E /R:0 /W:0 /NFL /NDL /NJH /NP`,
source AddOns and Account as authorized. No source Lua/CMD was executed.
AddOns copy: **112 top-level folders, 35,852 files, 3,746,522,953 bytes**.

Every busy consent said:
`Quit now stops it safely first; the next start picks it up again.`
Buttons: `Quit when safe`, `Keep running`.

| Entry / active work | Owned PID | Observed busy progress at consent | Confirmation to observed exit |
|---|---|---|---|
| Window / owner-size save | 17560 | 3,970 / 35,852 files, 81.8 MiB | **603 ms** |
| Native tray / owner-size save | 36192 | 16,332 / 35,852 files, 1.46 GiB | **533 ms** |
| Window / owner-size apply | 32436 | 6,757 / 35,852 files, 289.5 MiB | **1,861 ms** |
| Native tray / owner-size apply | 17052 | 8,850 / 35,852 files, 463.4 MiB | **1,562 ms** |

These are action-to-observed-exit upper bounds including the automation helper's
wait, not precise kernel exit latency. All four logs explicitly recorded
cancellation and `engine stopped: finished=true waited 10 ms`.
The saving copy retained its original AddOns count/byte total. Cancelled
applies retained the old synthetic live add-ons/settings; `initial-addon`
was still present, rather than a partial owner copy.

An earlier tray-apply request against PID 29432 finished applying before
confirmation; **it was excluded from the cancellation result** and repeated
with PID 17052. The successful apply and the later resumed apply each ended
with exactly **35,852 files / 3,746,522,953 bytes**, plus 109 included settings
files. No force-stop of any app was needed.

Evidence: `owner-*-quit.txt`, `owner-*-consent.png`, `tray-actions.txt`,
`owner-apply-counts.txt`, `retained\Owner.log`, `retained\OwnerPeer.log`,
`retained\OwnerTray.log`. Partial automation/tray-selection attempts are
distinguished from actual `tray: Quit` events in those logs.

### G5 — PASS: pruned-link settings preserved, not relinked/shared

PreserveB followed the initial A snapshot and quit. PreserveA's GUI retention
was reduced to **1/1**, then three new paired saves pruned B's old add-ons
description/archive without any timestamp manipulation. B's offline local
settings became `preserve-unshared-B`.

On B's return at 04:55:34:

- B published a **preserved**, not normal/current, settings description retaining
  its original old add-ons link (`...preservea-2777`, already absent).
- A's newest add-ons/settings applied. Both computers' live settings were
  `preserve-A-set-3`, including after later quiet checks.
- Extracting the small preserved archive with native `tar -xf` into the lab
  recovered exactly `preserve-unshared-B`.
- History said `its add-ons are no longer kept` and
  `kept from PreserveB, add-ons no longer available`; it did not pretend this
  orphan could restore its unavailable add-ons.
- There was no later normal B snapshot relinked to the new add-ons through
  shutdown at 05:01:36.

Evidence: `preserve-descriptions.txt`, `preserve-unpacked`,
`preserved-pruned-history.png`, `PreserveB\state\logs\wow-sync.log`.

### G6 — PARTIAL / FAIL for full A-25 disambiguation (H4)

History now renders kind, computer, local date/time and readable linked add-ons
names. Log includes, for example,
`Restored the state of settings from A, 1 Dec 20:47 as settings from A, 1 Dec 20:52`.
This is a substantial improvement over raw-id-only operation summaries.

However all five Retention restore points displayed
`settings from Retention, 1 Dec 20:53`, **153 B, 1 file, just now**, linked to
identically named `add-ons from Retention, 1 Dec 20:53`. Log save summaries
also reused those names. The short internal `id ...` is still needed to
distinguish/correlate these real, different settings choices. Thus readable
names are present, but the prior A-25 requirement to identify a specific point
without internal ids is not fully verified as fixed.
Evidence: `retention-default-links.png`, `history-before-restore.png`,
`readable-log.png`, Retention's log.

## Item 2: fix3 screens

- **Apply:** with 0 local / 1 group settings files, clicked
  `Apply the group's settings`; the synthetic `initial-setting` returned.
  Feedback: `The group's settings were applied here.`
- **Share:** emptied Account again, clicked
  `Share this computer's settings as they are`.
  Confirmation: `Share this computer's settings as they are? 1 files will be
  removed from the settings of every computer in the group (this computer has 0;
  the group has 1). The previous settings stay in History, where you can restore
  them.` Confirmed `Share these settings`; feedback:
  `This computer's settings were shared with the group.` The current snapshot
  had 0 settings files; the previous snapshot remained in the lab provider.
- **Recovered warning:** seeded a small synthetic
  `.wowsync\backups\recovered-check2-settings` folder while the app was stopped,
  then restarted. Overview persistently displayed
  `Files that appeared after an interrupted update were kept in <full lab path>.
  Delete them when you no longer need them.`
  This verifies rendering/discoverability only, **not actual crash rollback**.

Evidence: `lost-settings.png`, `lost-applied.png`, `share-as-is-confirm.png`,
`shared-empty.png`, `recovered-warning.png`, Screens' app log.

## Item 3: upgrade

Used the actual v0.4.1 EXE's six-step setup/consent GUI, not hand-authored
legacy enrollment. Its shared root was
`<lab>\UpgradeRealDropbox\WoW Sync`; legacy group data was under
`...\WoW Sync\WoWSync\groups\<id>`.

The candidate opened directly into Overview: **UpgradeReal**, group
**My add-ons**, **wowf / _forever_**, headline
`No snapshot yet — press Save add-ons on the computer whose add-ons are right`.
No setup screen or game-data apply occurred. Its config used Dropbox parent
`<lab>\UpgradeRealDropbox`; status data was under the correct
`...\WoW Sync\My add-ons\v2\computers\upgradereal.json`, not a doubled root.
The seven legacy files retained identical names, sizes, mtimes and hashes.

Then, while stopped, seeded the documented bad config: Dropbox set to the
legacy shared root ending in `WoW Sync`, with a doubled v2 folder containing
only `computers`. Restart repaired the config back to the Dropbox parent,
kept identity/group/name, and again showed No snapshot yet without setup.
The repair was not claimed to delete the old doubled status folder.
No repair or inspection of the owner's OD-7 files occurred.

Evidence: `v041-realshape-consent.png`, `upgraded.png`, `doubled-repair.png`,
`upgrade-legacy-{before,after}.csv`, UpgradeReal's lab state/log.
These are **dev-path upgrade observations**; normal non-dev startup was NOT RUN.
Post-upgrade shared writes observed here were status files, not a new snapshot save.

## Item 4: refusal without filling a disk

No elevation or New-VHD/Mount-VHD tooling was available. Instead, created a
zero-allocation **4 TiB logical NTFS sparse file** in a synthetic AddOns folder:
empty file → successful `fsutil sparse setflag` / `queryflag` → SetLength.
Free C: bytes before/after extending it were identical:
**854,639,980,544**; `queryrange` showed no allocated ranges.

Save immediately refused:
`Save add-ons didn't finish: Not enough free disk space for saving add-ons:
about 2.2 TB are needed and 854.6 GB are free on the drive that holds
<lab>\SpaceDropbox\WoW Sync\My add-ons\v2. Free some space and try again;
nothing was changed.`

The provider held **only its 324-byte computer status** afterwards: zero
archives/descriptions or temporary save files; no local `.wowsync` apply/staging
work was created. Original small synthetic files were unchanged. The sparse
input was deleted after GUI Quit.
This tests the real free-space comparison/refusal branch, **not an actually
nearly-full volume, quota behavior or disk-full mid-write recovery**.
Evidence: `space-sparse.txt`, `space-refusal.png`, Space's app log.

## Items 5–6: quiet and memory

- Quiet fixture: **108 samples over 600.994 seconds**, 04:45:27.807Z to
  04:55:28.804Z. Exactly one headline:
  `No snapshot yet — press Save add-ons on the computer whose add-ons are right`.
  No tray-update event occurred in its log; other exercised instances recorded
  tray changes, providing an event-path control. Native overflow showed the
  corresponding No snapshot yet tooltip text. This is sampled headline plus
  tray-event evidence, not continuous pixel/video monitoring or uniquely
  attributed icon samples for every instant.
- Dev log had quiet checks every approximately 60 seconds, **10–15 ms** on
  this small fixture. Owner-size quiet checks observed **82–271 ms** under
  concurrent lab work. Absence of those lines in **non-dev** mode is BLOCKED:
  every authorized executable launch must include `--dev`.
- Private resident measurement: native
  `Win32_PerfFormattedData_PerfProc_Process.WorkingSetPrivate`, filtered by
  owned PID. This is **not Private Bytes**.
  All sampled owner-save instances peaked at **50.320 MiB** private resident;
  the uninterrupted save had **43 samples**, peak **49.980 MiB**.
  Largest owner-save total Working Set **88.672 MiB** and Private Bytes
  **114.203 MiB**, reported separately.
- Actual GUI **Hide window** after full owner-size apply: all 13 samples had
  MainWindowHandle 0; **67.531 s**, private resident
  **35.039–47.172 MiB**. CPU delta **0.46875 s** =
  **0.694% of one core / 0.0289% of the 24-core host**.
- Separate post-apply GPU point: shared allocation **41,005,056 bytes**,
  dedicated **0**, not a GPU peak.
- Each simulated computer had one product process and no observed app-owned
  helpers. Multiple deliberately simultaneous lab computers are not represented
  as one real computer for the 100 MiB gate. Sampling can miss transient peaks;
  main sample spacing varied with the number of active instances.

Evidence: `quiet.csv`, `Quiet\state\logs\wow-sync.log`, `quiet-final.png`,
`memory.csv`, `memory-summary.csv`, `hidden-idle.csv`, `gpu.csv`,
`hide-window-prompt.png`.

Additional owner-size observations, not a new controlled baseline benchmark:
uninterrupted save **04:50:47–04:55:40 = 293 s** (second-resolution log),
add-ons archive **3,230,727,381 bytes**, settings **128,633 bytes** for
109 files / 1,281,715 included bytes. Earlier cancelled runs had already read
part of the source; this is not a cold-cache measurement. Resumed OwnerTray
apply began unpacking 04:57:49 and completed 04:58:18 (**29 s**, excluding
pre-unpack verification). No new v0.4.1 performance comparison was performed.

## Item 7: scenarios 1–8 smoke

| SPEC scenario | Status | Actual observation |
|---|---|---|
| 1 save/apply | PASS | A's GUI save at 04:45:21; B applied add-ons and linked settings at 04:45:23 and reached Up to date. Later changed synthetic bytes were checked on the receiving computer, not just status. |
| 2 after play | PASS | Owned copied-ping stand-in named `Wow.exe` inside B's lab variant; changed settings while running, Check now did not publish them. After stopping only owned PID 5580, publication at 04:46:12 reached A as `after-play-v2`. |
| 3 settings conflict | PASS | Offline A/B writes yielded Needs your choice; both copies in History. `Keep this computer's settings — settings from B...` was On/newer, group choice Off. Apply this choice yielded `offline-B-local` on both, no merge. |
| 4 restore/offline peer | PASS | B quit; A's History Restore confirmation said every computer follows and restore can be undone. Restored older group-v2 at 04:52:15; B restarted at 04:52:18 and followed group-v2, not its formerly current v3. |
| 5 unsaved add-ons | PASS | B's unsaved local add-ons triggered Needs your choice with `Use the shared add-ons` / `Save this computer's add-ons`; chose shared, observed group-v2. Later actual Undo last sync restored the prior local group-v2 from a subsequent apply. The save-mine branch was NOT RUN in this short smoke. |
| 6 WoW block | PASS | Separate owned stand-in PID 26652: A saved v3; B showed Waiting for WoW to close and still contained group-v2. After stopping only that lab PID, B applied `group-v3-game-block`. |
| 7 partial delivery | PASS | B offline; newest A archive copied within lab, provider copy truncated to half. B showed Waiting for Dropbox and retained group-v2. Restoring complete bytes + Check now applied `partial-next-v4`. |
| 8 upgrade | PASS | Actual v0.4.1 release enrollment, real-shaped root and unchanged legacy files; item 3 limitations apply. |

Save confirmation:
`Save the World of Warcraft: Forever (wowf) add-ons on this computer as the
group's snapshot? Every computer in the group will follow it. Your settings
are saved with it.`
Actual native tray menu/tooltip states included
`WoW Sync — Syncing… saving to Dropbox`,
`WoW Sync — Syncing… unpacking the shared copy`, Up to date, Waiting for Dropbox,
Needs your choice and No snapshot yet (some Windows accessibility names combined
the icon's initial label with its current tooltip). B's log recorded
`WoW Sync — Waiting for WoW to close` for scenario 6.

Evidence: `actions.txt`, A/B logs, `conflict.png`,
`conflict-preselection.txt`, `unsaved.png`, `game-block.png`,
`offline-follows-restore.png`, `half-delivery.png`, `delivery-complete.png`,
`undo-sync-consent.png`, `undo-sync-done.png`.
No real WoW process/updater was started, stopped or injected into.

## Item 8 and findings

Before any app launch, recorded **recursive names + LastWriteTimeUtc only**
for the three protected roots. Repeated after all owned apps exited:

| Root | Before / after entries | Added / removed / changed mtimes |
|---|---|---|
| `%LOCALAPPDATA%\WoWSync` | 38 / 38 | 0 / 0 / 0 |
| `D:\Dropbox\WoW Sync` | 38,131 / 38,131 | 0 / 0 / 0 |
| `D:\Games\World of Warcraft` | 73,863 / 73,863 | 0 / 0 / **2 directories** |

Listings were written 04:43:58–04:44:00Z before and
05:01:53–05:01:56Z after. The differing directory metadata was:

- `D:\Games\World of Warcraft\Data\config`:
  `2026-12-02T00:44:40.9400187Z` → `2026-12-02T03:45:38.7704572Z`.
- `D:\Games\World of Warcraft\Data\indices`:
  `2026-12-02T03:45:56.3336512Z` → `2026-12-02T03:45:56.6602755Z`.

The new timestamp values themselves precede this run's baseline. Attribution
is nevertheless **unknown**; neither app causation nor a clean equality gate
is asserted. No contents were opened to diagnose/repair these differences.
Raw evidence: `protected-{before,after}-{0,1,2}.csv`,
`protected-diff-2.csv`, `protected-summary.csv`.

### H1 — high — invalid dev fixture falls back to protected real discovery

The first A fixture lacked `.flavor.info`. Despite all mandatory lab flags,
owned PID 10392 logged `dev: enrol failed: This folder has no .flavor.info...`
and opened real setup discovery. The screen displayed the real game installation,
its build/folder count and real Dropbox/group names. Thus the product performed
out-of-scope discovery/metadata reads; this is **not** a pristine no-read run.
I selected/enrolled nothing, pressed that owned instance's Quit, and corrected
only the synthetic metadata for subsequent launches. No real contents were
manually opened and no outside write is attributed from this incident.
Evidence: `initial-setup.png`, A's log at 04:44:21–04:44:30.
This is an isolation incident, not proof of a fault in ordinary authorized setup.
Future invalid lab enrollment should fail closed rather than fall back to real
discovery.

### H2 — high verification gap — no-write equality gate is inconclusive

The two protected WoW directory mtimes differed above. Owner state/Dropbox
metadata matched, but a full clean-protected-world assertion cannot be made
on this shared host. This finding **does not claim the candidate wrote there**.
It needs a suitably isolated rerun/explicit disposition, not content inspection
or deletion of owner files.

### H3 — medium verification gap — non-dev quiet-timing absence not executed

The required all-launches `--dev` rule precludes a real non-dev negative test.
Dev presence and quiet stability passed; the opposite mode remains BLOCKED,
not inferred from the implementation author's test report.

### H4 — medium — same-minute History/Log names remain ambiguous

Distinct settings/add-ons points from one computer within a minute have identical
human-readable names, sometimes identical displayed sizes/file counts/ages too.
Only their internal short ids distinguish them. This is the remaining G6/A-25
limitation documented above; no product changes were made to address it.

## Other verification, cleanup and handoff

- COMMON's commands were attempted from this worktree with `CARGO_HOME` and
  `CARGO_TARGET_DIR` below the lab and `CARGO_NET_OFFLINE=true`:
  `cargo xtask verify --tier offline` and `cargo xtask verify --tier native`.
  Both exited **101 before tests**, missing the pinned GPUI Git dependency:
  `can't checkout ... you are in the offline mode (--offline)`.
  They are **BLOCKED prerequisites**, not behavioral passes or test failures.
  No dependency fetch or local product build was performed.
  Logs: `verify-offline.log`, `verify-native.log`.
- All owned app instances quit through their GUI; the two copied-ping stand-ins
  were stopped by their specific owned PIDs. Final registry/path-correlated
  inventory found **zero owned live processes**. Measurement commands completed.
  No unrelated app/game/updater process was controlled.
- Removed all owner-size copied game data, large provider archives, downloaded
  ZIPs/EXEs and isolated Cargo directories. Kept only small cited local evidence,
  synthetic fixtures and the names/mtime listings: **362 files / 42,818,168 bytes**
  at cleanup inventory. `artifact-provenance.json` retains hashes.
  Owner logs retained separately under `retained`; private owner copied payloads
  were deleted, never uploaded.
- Lowest recorded free C: **854,619,541,504 bytes**, final
  **869,422,718,976 bytes**, comfortably above 15 GB. D: was already below the
  common 15 GB target (**11,683,581,952 bytes free**); only the explicitly
  requested worktree/evidence lived there, no lab archives/data.
- Only this Markdown file is changed/committed in the worktree.
  `git -C D:\GitHub\wow-sync status --short` returned empty before the evidence
  commit; completion repeats the main-tree check after committing.
- Decisions made: local folder simulation clearly labeled; sparse-file demand
  safely exercises refusal without privileged mounts or filling C:; seeded
  recovery folder counts only as screen evidence; excluded the apply that
  completed before Quit confirmation; no assumption that dev upgrade proves
  normal startup, or that unexecuted non-dev/CI tests passed.
- No new worker launches, product decisions, paid services or publishing.
  Remaining overall run credits/model verification belong to the orchestrator's
  cumulative accounting; this worker did not reset or invent them.
