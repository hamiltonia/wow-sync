# R12-check — v0.4.1 dispatch-artifact verification

**Result: not all release gates pass.** G2 is a major settings regression;
G1 and G3 are minor privacy/status findings. The complete window-Quit matrix
also remains blocked/not run. This report does not approve release.

## Identity, authority and environment

- Packet: [R12-check](../packets/R12-check.md), [COMMON](../packets/COMMON.md),
  and the [D-34-approved plan](../PLAN.md). Role: independent verification.
  The packet specifies gpt-6.1-sol; runtime model attestation belongs to the
  orchestrator's launch record, not an inference from this packet.
- Checkout: `D:\GitHub\wow-sync.worktrees\R12-check`, branch
  `run012/R12-check`, starting HEAD
  `58b1ef767767418dacb3f5b9ac7f70c506874181`.
- Candidate: release dispatch **46205819572**, that same commit.
  The supplied ZIP was hashed **before launching it**:
  `50F7CBCBCF7E2B0A43BD133DE649FB61E08BAB9C2490E0E9DB6837C1EFE7B28D`.
  Extracted EXE SHA-256:
  `95C64BCE0911C0E6D76A2797C74797F886D2107C6E1EE6453C2325B10897FC4C`.
- v0.4.0 was downloaded from the GitHub release. ZIP SHA-256:
  `55681EBE4E086F8A9FF4F67746B9B2C8C14C0087E79BA0C785CC12D1AE591FEE`.
  EXE: `BF3F06C6F1B9FC134B800C865DA13AE70BB71D834354B13A2D3071EF4188DD8A`.
- v0.3.3 was copied from the previously downloaded R11 lab release and
  checked against its sidecar. ZIP SHA-256:
  `CE0445F9E7748DE7023DAF4F585348F98C9BF93094BDBB747D9A99C14CEF9697`.
- Actual host: Windows 11 Pro **10.0.26300**, x64, Intel Core i7-13700HX,
  16 cores/24 logical processors, 66,773,320 KiB visible RAM. Defender
  remained active. This is one Windows host, not the full supported-OS matrix.
- Candidate/baseline means the extracted release EXE only. No local app
  build was used, and no sub-agents were spawned.

## Check results

Statuses apply to the observations below, not entire acceptance rows.

| Packet/check | Status | Actual observation |
|---|---|---|
| 1: first/no-change/one-change publish timings | PASS | Both release artifacts measured on matched owner-size lab data; table below. |
| 1: about 40 small changes | PASS, folder workload | Forty existing add-on **folders**, not forty distinct logical packages, changed in each matched run. Forty distinct logical-package changes were NOT RUN. |
| 2: current publish/apply phase, name and counts | PASS | Long publish and apply showed the active operation and disabled `Syncing…`, not an enabled `Sync now`/idle Waiting headline. |
| 2: meaningful publish totals | FAIL | Denominators grow with completed counts; G3. |
| 3: tray Quit, shown/hidden, idle/publish/install | PASS | Actual owned native Quit-menu clicks; exit/resume results below. |
| 3: window Quit while shown, idle | PASS | Actual visible Quit button; successful idle samples include 31–104 ms. |
| 3: window Quit while shown, publish/install | BLOCKED | App-settings control unavailable during the scoped restart's initial pass; keyboard attempt could not obtain OS foreground ownership and sent no keys. |
| 3: hidden-window Quit during publish | BLOCKED | Owned WM_CLOSE hid the startup/setup window; it did not deliver Quit. |
| 3: hidden-window Quit while idle/install | NOT RUN | The hidden-window route stopped at the publish blocker; shown idle preparation is not counted as hidden idle. |
| 4: live Log, level filter, Copy | PASS | New lines appeared, warning/error filtering worked, Copy returned visible lines. |
| 4: Open log file | PASS, app action | Invoked action and app reported success. It opens file manager; external Explorer/editor presentation was not independently asserted. |
| 4: Log/Copy privacy | FAIL | Existing legacy lines remain unfiltered; G1. Newly emitted redaction passed the planted cases. |
| 5: same-variant WoW-folder change | PASS | Confirmed lab relocation kept group; settings source choice appeared. |
| 5: different-variant folder | PASS | Retail (`wow`) target refused from Forever (`wowf`) group; no cross-variant transfer observed. |
| 5: provider relocation to same group | PASS | Confirmation accepted the relocated copy with the same group identity. |
| 5: missing/other-group provider | PASS | Refused; active group/provider did not switch to the offered invalid target. |
| 5: list/switch groups, confirmation, retirement | PASS | Listed two groups; guided identity/scope ticks and leave/switch confirmation; old peer retained retired history and explicitly warned that its settings master was absent. |
| 5: scoped application roots | PASS | All 45 recorded launches had guarded lab install/state/provider/log roots. |
| 5: prove every OS write remains inside lab | NOT RUN | No global filesystem/registry trace; native shell/picker side effects were not audited. |
| 6: settings consent/master/intentional choice/restore | PASS | Fresh pair, completed-session sharing, competing peer push/master edit, peer choice and original restore converged. |
| 6: G13/G16 byte convergence | PASS, focused sequence | Prompt peer-choice then original restore reached identical A/B bytes without cleanup choice and remained converged on later passes. |
| 6: historical G16 paired headline/tray/hash corpus | NOT RUN | No claim to the historical repeated, subsecond native-status matrix or soak. |
| 6: automatic settings after folder change + Keep | FAIL | Fresh independent reproduction; G2. |
| 6: all six v0.3.3 code operations | PASS | Update/add/remove in both directions; independent content hashes and absence checks. |
| 6: hidden-window private resident memory | PASS, sampled | Maximum observed 64.02 MiB; details below. Long-run growth/full A-29 workload NOT RUN. |
| 7: owner-data access boundary | PASS, worker conduct | No owner state/log, real install, Dropbox, Demo or owner-running app was accessed. |
| 7: owner's log audit | NOT RUN | Explicitly assigned to orchestrator; prohibited for this worker. |

### Additional review-fix checks

| Fix | Status | Observation |
|---|---|---|
| F-1: unchanged publisher repairs same-size corrupt object | PASS | Peer initially could not install; sole resumed publisher repaired it without new source publication; peer converged. |
| F-2: folder-change hold, Keep recovery, second Share confirmation | PASS | No automatic new-folder broadcast before choice; Keep retained replaced bytes; Share required another confirmation. |
| F-2: continued normal master sharing after Keep | FAIL | G2, separate from the three passing UI/safety subchecks. |
| F-3: read-only settings/computer lookups during apply | PASS | Opened App settings, Settings sync and Computer & group during one owner-size apply; all 33 logical add-ons completed in that same pass. |
| F-4/RR-3/FC-1: newly emitted log + diagnostics privacy | PASS | Tested configured roots, another absolute path, and spaced account/realm names; saved diagnostics contained none of the planted private strings. |
| F-4/RR-3/FC-1: legacy Log/Copy privacy | FAIL | G1. Diagnostics export was clean; it omits the raw legacy tail rather than proving every old line was rewritten. |
| F-5: game running in proposed new folder | PASS, simulated signal | Lab copy of Windows PING.EXE named `Wow.exe` was detected at target; folder change refused. No real game/add-on Lua was executed. |

## Matched owner-size timing and bytes

Only approved earlier-lab `R11-check\round2\A\_forever_\Interface\AddOns` data was
copied; the real install was not read. Synthetic `wowf` identity metadata
was supplied separately. v0.4.0 ran first, then v0.4.1, avoiding overlapping
benchmark runs. Each had its own install, state, provider and empty peer.

All values are the application's **whole-pass** `pass summary` milliseconds,
not upload-only timers. One trial per phase; no newly invented speed gate.

| Phase | v0.4.0 (ms) | v0.4.1 (ms) |
|---|---:|---:|
| First publish | 91,704 | 106,729 |
| Requested no-change pass | 304 | 335 |
| One small file addition in an existing add-on | 9,462 | 3,322 |
| Small file additions in 40 existing folders | 8,925 | 3,351 |
| Peer's first apply, whole pass | 380,714 | 439,031 |

Initial setup inspection was separate: 262,242 ms versus 207,536 ms.
Small-change passes improved substantially; first publish and first apply
were slower in this single trial. The copied set has 119 folders but 33
logical packages; folder counts must not be relabelled as package counts.

Final source and peer, for **both versions**, independently matched:
**36,195 files / 3,772,228,555 bytes**, no missing/extra/different files.
Sorted relative-path/content SHA-256 tree digest:
`62c51ad5cd773497583c3e0b2d416ba228a6618d3880a93aa6864f8f6d46b151`.
The original sequential checker was stopped for runtime cost; the completed
checker used eight bounded readers, rejected reparse links, hashed every
file in all four trees and exited 0. This did not overlap timing collection.

Raw: `bench040\timings.txt`, `bench041\timings.txt`, per-state app logs,
`bench-shape.json`, `bench-reference-hashes.json`,
`bench-independent-comparison.json`, `compare-benches*.py`.

## Quit: valid results and procedural blockers

Fixture: 40 synthetic logical add-ons, each with 160 unique 32 KiB binary
files plus its TOC: 6,400 binary files, 200 MiB. No imported code executed.
Native menu ownership and actual clicked item were checked before sending
the physical Quit click; only the recorded candidate PID was observed.

| Actual tray Quit | Idle | Publishing | Installing |
|---|---:|---:|---:|
| Window shown | 224 ms | 249 ms | 1,056 ms |
| Window hidden | 244 ms | 256 ms | 1,297 ms |

Exit times are from `quit-results.jsonl`; console reporting can add a few
milliseconds. Every listed operation exited within two seconds, so no
waiting-sheet timing is substituted or claimed.

- Shown interrupted publish retained **264** objects; hidden retained
  **143**. Restart rewrote **zero** already-present objects (mtime comparison).
- Both interrupted publishes created **zero** new source state files and
  changed **zero** old state records.
- Both interrupted installs left **zero** partial live add-on folders.
  Restart completed all 40; a separate checker verified all **6,400 binary
  hashes per peer**, zero mismatches. Quit requested/safe-stop/ready lines
  are present in the corresponding app logs.
- Original synthetic WM_COMMAND/menu probe and unscrolled/clipped UIA
  attempts were harness failures, not product failures. Corrected tray
  runs are `quit2-tray-shown` and `quit2-tray-hidden`.
- Shown-window idle Quit works after scrolling its actual button into view.
  During the restarted publishing/applying passes, `App settings*` was
  unavailable. The attempted foreground-guarded Ctrl+Q failed the guard;
  **no keys were sent**, so no exit claim follows.
- For hidden-window testing, the GUI saved `closing_quits=1`, but
  `first_close_seen=0` remained. At startup, WM_CLOSE produced
  `close requested` / `window hidden`, not Quit; the process stayed alive.
  Source `app.rs::close_step` confirms setup-mode Close is Hide. This was
  not a valid Quit delivery, so it is a procedural blocker, not a measured
  two-second product failure. Remaining hidden cases were not run.

Raw: `quit-results.jsonl`, `quit-resume.jsonl`, `quit2-*` logs,
`quit3-window-hidden`, `shown-apply-attempt.json`,
`independent-resume-hashes.json` in each completed tray run.

## Settings, corruption and compatibility detail

- **F-1:** preserved size and mtime while corrupting Alpha's object.
  Expected content SHA-256
  `883CD60D456F10CD9A2747AFEA3FEA4667B2D7284FFF118DB75DDAF029193EE7`;
  corrupt SHA-256
  `00E0689C73A0D95D7DBA1F28C955114C68EFF6C6A9323C5EBD0A214668A38DBC`.
  Other publishers were paused or outside the group. New E had no live
  Alpha until B resumed and repaired the object. B's newest source-state
  file predated corruption (01:14:59Z versus approximately 01:16:54Z);
  repair occurred approximately 01:17:15Z. The screenshot's Waiting text
  is not misrepresented as an explicit hash-error message.
- **Settings regression sequence:** synthetic matching account, consent,
  R12A master, ordinary completed session, intentional dirty master versus
  explicit peer push, choose peer, then promptly restore the original.
  A/B ended at
  `24A2F3CD023F69A66702ACE946DA693542FD8B6CF882931E3384F363EB1C0F01`
  (`A-original`), with no additional cleanup choice. `settings2\g13-result.json`
  and later passes preserve the focused result, not a historical soak.
- **v0.3.3:** candidate A to release B update/add/remove, then B to A
  update/add/remove all passed. `compat\results.jsonl` preserves UTC times,
  independent TOC/main.lua hash checks and `absent/absent` removal results.
- After group switch, the remaining peer explicitly said R12A was the
  settings master but was no longer active, and that nothing was chosen
  automatically. Retired history remained visible.

## Hidden memory

Native `GetProcessMemoryInfo` private-working-set counters sampled the
owner-size candidate A logical computer after UI use, with zero visible
owned windows. No app-owned child process was present at the final process
snapshot. Other lab logical
computers are not treated as helpers of this instance.

| 60-second sample | Samples | Peak private resident | Peak private commit | Peak working set |
|---|---:|---:|---:|---:|
| External UIA clients still retained | 1,860 | 67,129,344 B / 64.02 MiB | 135,110,656 B | 111,067,136 B |
| Separate pure sampler, controllers/UIA released | 1,879 | 65,843,200 B / 62.79 MiB | 133,824,512 B | 109,780,992 B |

Both are below 100 MiB **private resident**, not an invented private-commit
limit. GPU snapshot, separately: 0 dedicated / 21,065,728 B shared;
this was not a GPU peak measurement. Sampling was approximately 25–33 ms,
not a long soak. An earlier visible-window sample is excluded.

Raw: `bench041\memory-A-client-present*`,
`bench041\memory-A-client-free*`, `gpu-A-snapshot.json`, `memory.ps1`.
The JSON empty-child array serialized as `[null]`; it means no child PID,
not a hidden child.

## Findings

### G1 — minor: legacy Log and Copy expose paths and spaced identities

Intent: PLAN goal 3, R-15/A-33; F-4/RR-3/FC-1.

1. Before restart, place synthetic prior-run lines in the scoped log:
   current lab WoW/provider roots, a quoted other absolute path with spaces,
   and `WTF\Account\LAB ACCOUNT WITH SPACES\LAB REALM WITH SPACES\...`.
   Also retain an actual v0.4.0 startup line containing its lab state path.
2. Restart candidate, open Activity → Log → Copy.
3. Inspect displayed/copied lines, then separately preview/save diagnostics.

Expected: Log/Copy's advertised privacy contract hides paths and identities.
Actual: old lines appear/copy verbatim; fresh startup lines correctly use
`<path>`. Diagnostics are clean and omit the raw tail. Older files not being
rewritten does not make the live Log/Copy contract pass.

Raw: `small\legacy-after-restart-copy.txt`, app log,
`diagnostics-export-verbatim.txt` (copy of the actual GUI-saved export).
Screenshot: [legacy log](R12-check/legacy-log-privacy-restart.png).

### G2 — major: Keep after master-folder change disables later automatic sharing

Intent: R-07/R-08, A-11/A-12; coupled to F-2.

1. On a fresh group (`source-recheck`), enable matching synthetic account
   settings, make A master and share `A-baseline`; B receives it.
2. Change A to same-variant A2 containing different saved settings.
3. Choose **Use the group's settings**. A2 receives the group copy and the
   36-byte `A2-baseline` is kept in recovery.
4. Start a lab dummy game at A2, edit Alpha to
   `new-folder-play-session`, finish the session, and observe further passes
   with consent on, no global/add-on pause, no pin or pending source choice.

Expected: subsequent completed master sessions share normally.
Actual: A captured the new session but B stayed at `A-baseline`.
Saved epoch has `epoch_clean:false`, `capture_seq:3`,
`capture_kind:"session_end"`. No extra restore history is required to reproduce.

At 01:26:19.640821Z:
- A live hash: `3BB2A4E7678F9F0C462BC5CB42F5799A83DC2853A97ECAE93A2129085B92E94A`.
- B live hash: `DF3747CE8F31DCFA2B093C2E9768CDADA4285F91D4F41DAC1AF0375645B522AB`.
- Kept recovery: `6A5B8B1B14ECBBDB062742F51B59BF1994F936C45DAE992C85F8F76AF6A836A4`.

Control: in `settings2`, explicit source Share plus its second confirmation
restored normal later automatic session publication (`epoch_clean:true`).
The failure also appeared in earlier `small`/`settings2` Keep scenarios.

Raw: `source-recheck\after-keep-session.json`,
`captured-settings-local.json`, `captured-settings-epoch.json`,
`keep-recovery.json` and both app logs.
[Source-choice screenshot](R12-check/settings-source-choice.png) establishes
the choice UI; byte/epoch evidence, not that screenshot alone, proves failure.

### G3 — minor: publish counts imply completion while totals keep growing

Intent: PLAN goal 2, R-12/A-25.

1. Start the candidate's owner-size first publish.
2. Observe early and late active-publish headlines.
3. Compare with the complete pass/object count.

Expected: totals describe remaining planned work, or clearly indicate an
unknown/incremental total.
Actual: early **682 of 682 files, 14.8 of 14.8 MB**, later
**33,204 of 33,204 files, 2.9 of 2.9 GB**, while substantial work remained
(complete publication: 35,743 objects). Both numerators and denominators
grow together, implying completion by arithmetic. The busy name/button and
indeterminate activity bar are correct; no literal 100% bar is claimed.

Screenshots: [early publish](R12-check/candidate-first-publish.png),
[late publish](R12-check/candidate-publish-late.png),
[apply during lookup](R12-check/apply-settings-lookup.png).

## Boundaries, retained evidence and handoff

- Every recorded launch used `--dev --install --state --provider` inside
  `D:\WoWSyncLab\R12-check`, and `WOWSYNC_LOG` there. The launcher also
  redirected USERPROFILE/HOME/LOCALAPPDATA/APPDATA to a lab profile.
  Native folder picker was usable through its owned Win32 Folder edit and
  confirmation controls; no picker blocker is claimed.
- No real settings/provider files were imported. Add-on copies stayed
  read-only with respect to the earlier lab. Add-on Lua, SavedVariables
  and legacy CMD metadata were never executed.
- Cleanup revalidated **PID, creation time, then EXE path**. All recorded
  apps are gone; recorded synthetic games were already stopped. Only
  task-owned PIDs were stopped. Completed benchmark apps were stopped
  after timing/memory collection, before final byte comparison.
- Raw evidence remains local at `D:\WoWSyncLab\R12-check`.
  `raw-manifest.json` seals **600** scripts/logs/JSON/CSV/screenshots/state
  evidence files, excluding mutable OS profile caches and payload trees.
  Manifest SHA-256:
  `2b375fe9fcf730292f6935aa09446351dc739039596c94ca999f3d7e7d315006`.
  Payload-byte checks have their separate complete hash ledgers.
- Only this Markdown and six small, owned-window/lab-only screenshots are
  committed. [Retired-master warning](R12-check/retired-master-settings-peer.png)
  records the retirement result.
- Main checkout status was checked and clean; this worker made no changes
  in `D:\GitHub\wow-sync`.
- Evidence-document validation: all nine relative links resolved and
  staged `git diff --check` passed. This is not a substitute for app tests.
- NOT RUN: local offline/native Cargo tiers, macOS/ARM/stable-OS matrix,
  real Dropbox/cross-platform transfer, owner log audit, global OS-write
  tracing, full historical G16/status permutations and long-run memory soak.
  Other workers' test claims do not replace these dispatch observations.
- Next: fix G2 and the G1/G3 privacy/status contracts; independently
  reverify a new dispatch artifact and finish the valid window-Quit matrix.
  No numeric remaining-credit claim is invented; D-34 specifies no AIU
  ceiling, and no nested worker budget was created.

## Round 2 — dispatch 46221408518

**Result: G1/G3 and the required shown-window Quit checks pass, but G2
still fails for a session started immediately after Keep (G4 below).
No release approval.**

### Artifact and scope

- Assigned branch fast-forwarded to
  `772a0f1203921fcf2f09fe1a0a2ec7e214d57ece`.
- First action was hashing the supplied `artifact2` ZIP; it matched
  `E612DFCCC0049DB1FD76C0DB3018D7F98AD43870630076413FF12880B8939075`.
- Extracted dispatch EXE, never a local build:
  `C471B10F248CED3DB94A55875B41D1CE5B53E779CFAE72F1EB7B7D6724A22983`.
- New labs use `round2-*` names under the same permitted lab root. The
  earlier owner-size add-on tree was copied read-only; settings fixtures
  were created fresh. Host, synthetic identity and hard boundaries remain
  as above. No sub-agents, owner-state access or real game/add-on execution.

### Results

| Requested item | Status | Observed result |
|---|---|---|
| 1: exact G2 baseline → change → Keep → session → end | FAIL | Fresh reproduction: A captured the session, B retained baseline for 90 seconds; G4. |
| 1: pause before choosing a source | PASS | On the next folder change, a completed session remained unshared while the choice was pending. |
| 1: delayed post-Keep control | PASS | With 15 seconds of idle passes after Keep, epoch was clean and the next completed session reached B. This does not replace the failed exact case. |
| 2: G1 legacy Log and Copy privacy | PASS | All planted paths and spaced identities absent from native Log text and Copy; old lines remained present, redacted. |
| 3: G3 fixed publish totals | PASS | 118 native headline samples, one total (35,745), zero premature equal counts; early/late screenshots. |
| 4: shown sidebar Quit during publish | PASS | Actual active publish interrupted; 74 ms exit; clean restart and no object rewrites. |
| 4: shown sidebar Quit during install | PASS | Actual active apply interrupted; 1,057 ms exit; no partial live folder; complete verified restart. |
| 4: shown idle Quit | PASS | Actual button exits, including 94 ms and 78 ms; deferred UI readiness was rechecked before invoking. |
| 4: hidden idle window Quit | PASS | Valid loaded-main close policy, first-close sheet handled; zero visible windows, 83 ms exit. |
| 4: hidden publish/install window Quit | NOT RUN | Not expanded beyond the valid hidden-idle route and required shown-busy cases. |
| 5: F-1 unchanged-source repair | PASS | Same size/mtime corrupt object rejected by C, then repaired by sole resumed publisher A; source records unchanged. |
| 5: F-2 pause/Keep recovery/Share confirmation | PASS | Pause held; Keep recovered original A2 bytes; first Share opened confirmation, cancel preserved B, final confirmation converged. |
| 5: small-change publish timing | PASS | Owner-size pass summary: 3,298 ms. |
| 5: hidden memory ≤100 MiB | PASS, sampled | Peak private resident 62.94 MiB over 60 seconds, all windows hidden. |
| 5: one v0.3.3 operation each direction | PASS | Update 1.1 candidate→0.3.3, then 1.2 reverse; TOC and main.lua hashes matched. |
| Optional second paired first-publish/first-apply timings | NOT RUN | An unpaired candidate first publish was measured; no second baseline/apply pair is claimed. |

### G4 — major: Keep still loses automatic sharing if play starts before the next idle pass

Related intent: R-07/R-08, A-11; remaining G2 failure, narrower than the
round-one permanent failure.

**Executed reproduction, fresh `round2-source-recheck`:**

1. Create A/B, enable matching synthetic account settings, choose A master
   and explicitly share `A-baseline`; verify both live hashes match.
2. Change A to A2, whose settings contain `A2-baseline`. Observe the pending
   source choice and B still at the group baseline.
3. Choose **Use the group's settings**. Wait until A2's live file actually
   equals B's baseline; retain the original 36-byte A2 recovery copy.
4. Without an extra settling/idle delay, start the lab `Wow.exe` signal
   from A2. After five seconds, edit Alpha to `new-folder-play-session`;
   five seconds later stop the recorded dummy process.
5. Observe subsequent normal passes for 90 seconds, without another choice,
   pause, pin, restore or explicit push.

Expected: the next completed master session publishes normally once Keep
has adopted the group copy. No undocumented idle window is required.

Actual at **04:18:49.462198Z**:

- A: `3BB2A4E7678F9F0C462BC5CB42F5799A83DC2853A97ECAE93A2129085B92E94A`
  (`new-folder-play-session`).
- B: `DF3747CE8F31DCFA2B093C2E9768CDADA4285F91D4F41DAC1AF0375645B522AB`
  (`A-baseline`).
- Captured epoch: `epoch_clean:false`, `capture_seq:3`,
  `capture_kind:"session_end"`.
- Keep recovery still contains `A2-baseline`, 36 bytes, SHA-256
  `6A5B8B1B14ECBBDB062742F51B59BF1994F936C45DAE992C85F8F76AF6A836A4`.

The UI says **Changed here, not shared** while its main headline says
**This computer is up to date**. [Native failure view](R12-check/round2-keep-session-failed.png).

**Control and narrowing:** a later Keep, followed by 15 seconds of idle
passes, persisted `epoch_clean:true` before play. Its next completed session
converged to `5373EB81984206852795DEBED5B76463C5DC83FAEC5F8A9E53488DCB24B1C8ED`
on A2/B. Keep resets authority activation; the new `Case::InSync` repair
only runs on a subsequent idle evaluation. Starting play before that
evaluation preserves the dirty epoch. The control does not erase the fresh,
immediate-session failure.

Raw: `round2-source-recheck\baseline.json`, `before-keep.json`,
`keep-recovery.json`, `after-keep-session.json`, `after-keep-epoch.json`,
`delayed-keep-before-session-epoch.json`, `delayed-keep-session-control.json`
and app logs.

### Other passing observations

- **Legacy privacy:** fresh log seeded before launch with the prior v0.4.0
  startup line, current lab roots, another quoted spaced path and spaced
  WTF identities. Copy contained `<wow>`, `<provider>`, `<path>`,
  `<account>\<realm>\<character>`, and none of the planted private strings.
  Native Log text independently passed the same checks.
  [Redacted legacy Log](R12-check/round2-legacy-log.png).
  Raw: `round2-legacy\planted-lines.txt`, `copied-log.txt`, `log-ui.txt`,
  `privacy-result.json`.
- **Planned totals:** early **1 of 35,745 files checked**, late
  **26,918 of 35,745 files checked**; byte total stayed 3.5 GB in these views.
  All 118 sampled publishing headlines had the same file total and
  `done < total`; no sampled premature `N of N`. First-publish whole-pass
  summary was **91,706 ms**, excluding initial setup inspection.
  [Early](R12-check/round2-publish-early.png) /
  [late](R12-check/round2-publish-late.png).
  Raw: `round2-owner\publish-observations.json`, `publish-result.json`,
  `small-change-timing.txt`, app log.
- **Shown busy Quit:** `round2-window2` used the runtime's immediate
  **started publishing changes** line, not deferred app phase logging.
  [Publishing sidebar](R12-check/round2-window2-publish.png) /
  [installing sidebar](R12-check/round2-window2-install.png).
  Interrupted publish retained **125** objects, rewrote **zero** on restart,
  created **zero** new source records and changed **zero** old records.
  Interrupted apply left **zero** partial live folders; restart completed
  40 add-ons and independently verified **6,400 binary hashes**, zero
  mismatches. Actual Quit/ready lines occur while the runtime operation
  is active. Both exits met two seconds; no waiting-sheet timing is substituted.
  Raw: `round2-quit-results.jsonl`, `round2-window2\publish-resume.json`,
  `apply-resume.json`, `independent-resume-hashes.json` and logs.
- **Procedural exclusions:** first `round2-window` publisher Quit was
  delivered after completion because its phase-log trigger was deferred;
  its new state record is not claimed as an interrupted-publication pass.
  Its valid apply also resumed with all 6,400 hashes matching. At final idle
  restart, an initial check found no accessible button; a later readiness
  check found the visible control and measured successful actual invokes. These
  are retained harness attempts, not additional product findings.
- **Hidden idle:** GUI set closing-quits, first close displayed the sheet,
  Hide preserved `closing_quits=1` and `first_close_seen=1`. A second owned
  WM_CLOSE, with zero visible windows in the loaded main view, exited in
  83 ms. Raw: `round2-hidden-idle.json`.
- **F-1:** bad hash `3B217F90B879555CE94811185E9ED69DBDDBD2DF093208483FF8B3A5E2577D57`
  replaced by original `883CD60D456F10CD9A2747AFEA3FEA4667B2D7284FFF118DB75DDAF029193EE7`.
  A/B were paused; C had no live Alpha and blob remained bad. Resume A only:
  blob repaired and C converged; A source records **3 before/3 after/0 changed**.
  Raw: `round2-source-recheck\repair-result.json`.
- **F-2:** a completed A3 session while source choice remained pending did
  not reach B. Cancel from Share confirmation also left B at the baseline;
  final confirmation applied the selected A3 bytes. Raw:
  `pending-session-held.json`, `share-confirmation-ui.txt`,
  `share-cancel-peer.json`, `confirmed-share.json`.
- **Memory:** standalone native sampler after owner-size UI use:
  1,864 samples / 60.352 seconds / zero visible-window samples.
  Private resident peak **65,994,752 B (62.94 MiB)**; private commit
  **133,795,840 B**; working set **106,450,944 B**. No app-owned child at
  final snapshot (`[null]` serialization again means empty). No full soak
  or new GPU peak claimed. Raw: `round2-owner\memory-A.csv`,
  `memory-A-summary.json`.
- **v0.3.3:** both update directions checked main.lua and TOC independently;
  exact hashes/UTC are in `round2-source-recheck\compat-results.jsonl`.
  This is the requested two-operation spot check, not another full six-case run.

### Round 2 handoff

The failed immediate G2 case remains a release blocker; fix G4 and
independently rerun that exact sequence, not only the delayed control.
No other new product finding is asserted.

All **59 cumulative recorded launches** passed the lab-root audit; all
recorded apps are now gone. Cleanup stopped only identity-revalidated
owned PIDs; synthetic games had already been stopped. Both worktrees were
clean before this evidence append; no worker changes appeared in main.
Six additional owned-window/lab-only screenshots accompany this appendix.

Local `round2-raw-manifest.json` seals **831** evidence files; SHA-256:
`a52592e70f59f42e40bddf7a37b021dbe26b8c0448aa86fb174ce93e3ba455c3`.
It has its own name; the historical round-one manifest was not overwritten.
As before, payload trees/OS caches are excluded, and payload byte checks
have independent ledgers. No Cargo tiers, real Dropbox, owner log audit,
global OS-write trace, full historical status matrix or long soak were
performed by this worker in round 2.

Appendix validation: all 15 relative evidence links resolved and
`git diff --check` passed.

## Round 3 — ec61564 release-dispatch artifact

**G4 is closed on this artifact. All mandatory round-three checks below
pass within their stated scope. Hidden-window busy Quit remains NOT RUN;
this is not approval of the complete historical Quit matrix or release.**
No new G5+ product finding is asserted.

### Artifact and scope

- Same assigned checkout and branch, fast-forwarded to
  `ec61564e29730d0801fc870efab748f4ecb6d92c`.
- Dispatch [46227079375](https://github.com/hamiltonia/wow-sync/actions/runs/46227079375):
  GitHub MCP independently returned `release`, `workflow_dispatch`,
  `completed/success`, and that exact HEAD.
- ZIP `artifact3\wow-sync-0.4.1-windows-x64\wow-sync-0.4.1-windows-x64.zip`
  was hashed as the **first round-three action**, before extraction/launch:
  `E6FE8B86A22D72BC7B664D0EC468A11AF540DBB3B31F9688B514D71DDD9301DD`.
  Extracted `candidate3\wow-sync.exe` SHA-256:
  `25755D35A73C610F3A081EE66CD4041E95C5B12A7F06030EF4B13E512372EDA0`.
- The baseline release ZIP still hashes to
  `55681EBE4E086F8A9FF4F67746B9B2C8C14C0087E79BA0C785CC12D1AE591FEE`.
  No locally built application was used.
- Same Windows host, approved synthetic/lab-copied data, and guarded
  install/state/provider/log/profile roots under `D:\WoWSyncLab\R12-check`.
  Settings pairs used fresh `round3-source` and `round3-source-running`
  groups. Every candidate/baseline launch included all required lab flags.
  The owner log audit remains orchestrator-only.
- The timing pair finished before 05:52 UTC. Later optional/memory work
  occurred after an uncharacterized wall-clock gap, around 20:00 UTC.
  That gap is **not** measured soak evidence or an application timing.

### Round-three status table

| Requested check | Status | Observation |
|---|---|---|
| G4 immediate Keep → play → session end | PASS | B received the exact new session; no settling delay after adopted bytes. |
| G4 Keep while A2's dummy game already runs | PASS | No live overwrite/publication while running; group applied after exit, in-between bytes retained, next session reached B. |
| Pending source choice still pauses settings | PASS | Both fresh pairs held the shared baseline; the second included a completed, edited pending-choice game session. |
| Unshared master's headline | PASS | 16/16 native samples said `Settings changed here — not shared yet`; zero said up to date. |
| G1 legacy Log and Copy | PASS | Planted roots, quoted absolute path and spaced account/realm/character names absent from both outputs. |
| G3 owner-size fixed totals | PASS, sampled | 87 publishing samples, exactly one total, 35,746; zero equal done/total samples before completion. |
| Visible sidebar Quit during publish | PASS | Actual visible sidebar button, 116 ms; restart retained uploaded objects and completed. |
| F-1 unchanged-publication corruption repair | PASS | Same size/mtime corruption rejected, repaired, peer converged; publisher source records unchanged. |
| One small-change publication timing | PASS | Native whole-pass timing 3,201 ms for one 29-byte inert file addition. |
| Hidden memory ≤ 100 MiB | PASS, sampled | Supported hidden-start fallback: peak private resident 52.25 MiB, 1,872 samples, no visible-window samples. |
| One v0.3.3 code operation each direction | PASS | Unambiguous 1.1 then 1.2 updates; TOC and main-file hashes matched. |
| Optional additional matched first publish/apply pair | PASS | Both released EXEs measured; complete initial peer trees independently hashed equal. |
| Optional hidden-window busy Quit | NOT RUN | Visibility/first-close preparation failed before the actual hidden Quit; no exit/resume pass claimed. |
| Extra visible install Quit/restart | PASS | Sidebar Quit 162 ms; zero partial live folders; 40 folders resumed, all 6,400 binary hashes matched. |

### G4 — major, closed

**Immediate case, same reproduction as round two.** Establish A's shared
baseline and B's matching copy; move master A to A2; choose Keep. Observe
A2's live Alpha bytes equal the group's baseline, then start the dummy
game immediately, edit Alpha five seconds later, wait five seconds and
stop only the owned dummy PID. No added idle pass/settling delay:
adopted bytes observed at `05:36:54.0226661Z`, game started at
`05:36:54.1760386Z` (about 153 ms later).

Expected: that session is automatically shared. Actual: A2 and B both
became
`3BB2A4E7678F9F0C462BC5CB42F5799A83DC2853A97ECAE93A2129085B92E94A`,
the exact value that failed to reach B in round two.
Raw: `round3-source\immediate-result.json`, app logs and action ledger.

**Running-at-Keep variant.** On a second fresh pair, first prove a session
edited during the pending choice stays local. Start the A2 dummy again,
wait five seconds, choose Keep while it is alive, then edit Alpha and
wait five seconds. `running-hold.json` recorded game alive, live edit
held and peer unchanged. After stopping it, A2 adopted the group baseline
and B remained unchanged. The next ordinary session reached both with
SHA-256
`BB8CA8EEF3E8ABA60A4E5C0ED784417E2E170859FB3468AE19BCD6EBAB2FF6C4`.

The in-between **51-byte** edit was independently found at the indexed
local recovery payload
`A2\_forever_\.wowsync\settings-recovery\6800066dcf99835668e06e8386fc01ba\0`,
SHA-256
`BD74018028FED45C7DD00686179C98FB888C734DFC43049344E7AD12DE2D3AD6`.
The GUI offered the 51-byte copy “replaced by the settings master”.
Choosing that recovery entry and its **Restore** confirmation restored
those exact bytes at A2 and B; no terminal performed the restore.
Raw: `running-hold.json`, `running-adoption.json`, `between-recovery.json`,
`next-session-result.json`, `gui-recovery-result.json` and recovery UI dumps
under `round3-source-running`.

Harness qualifications, not product failures: the original next-session
poll hit a temporarily unavailable B file while B's apply was occurring.
The logged B apply and later stable full hashes establish receipt; the
first-case results were not overwritten. The initial recovery search
incorrectly looked for `Alpha.lua`; recovery files are indexed payloads
such as `0`. The corrected byte hash and actual GUI restore, not that
empty search result, establish preservation/recoverability.

![Recovered in-between settings through the GUI](R12-check/round3-running-recovery.png)

### Unshared master status, G1 and G3

- To create a genuine unshared master, pause B, edit its settings, use
  A's **Change master… → Use R12B as the settings master**, then resume B.
  B was no longer paused; its local differing initialization remained
  unshared. All 16 native headline samples contained the required phrase,
  none the up-to-date phrase. Raw: `round3-source\unshared-headlines.json`,
  `unshared-headline-result.json` and `unshared-master-ui.txt`.
- G1: fresh seeded legacy file, Activity → Log → Copy. Copied text length
  2,570; zero planted-literal leaks in native Log or Copy. Legacy entries
  remained visible as `<wow>`, `<provider>`, `"<path>"` and
  `WTF\Account\<account>\<realm>\<character>\...`.
  Raw: `round3-legacy\privacy-result.json`, native dump and copied log.
  This is not another diagnostics-export test.
- G3: early native headline read **“Publishing ArkInventory: 1 of 35,746
  files checked, 3 KB of 3.5 GB”**. All 87 publishing observations had the
  same total; no observed premature `N of N`. Counts are the runtime's
  planned de-duplicated file/tree objects, not the physical file count.
  Sampling does not claim every intervening rendered frame.
  Raw: `round3-owner\publish-observations.json`, `progress-result.json`.

![Unshared master headline](R12-check/round3-unshared-master.png)
![Legacy Log redaction](R12-check/round3-legacy-log.png)
![Early planned publication total](R12-check/round3-publish-early.png)

### Quit and focused regressions

The initialized `round3-window` pair was paused before adding the
40-package/200-MiB synthetic fixture. Publish Quit used the runtime
**started publishing changes** marker, not deferred phase-summary text.
The button was visible, inside the owned window, and in its sidebar.

| Actual visible action | Exit ms | Restart evidence |
|---|---:|---|
| A publishing, sidebar Quit | 116 | 171 retained objects; 0 rewrites; 0 new/changed source records at interruption. |
| B installing, sidebar Quit | 162 | 0 partial live folders; 40 complete folders after restart; 6,400 binary SHA-256 matches. |
| A/B idle after restart | 59 / 73 | Actual visible sidebar/setup Quit buttons exited. |

Raw: `round3-quit-results.jsonl`, `round3-window\publish-resume.json`,
`apply-resume.json`, `independent-resume-hashes.json` and app logs.

Hidden-busy attempts are deliberately not passes: the first coarse guard
matched a preceding no-change summary; subsequent first-close/Hide
preparation did not expose the needed actionable control/finite UIA
bounds. Neither attempt delivered the intended second, hidden WM_CLOSE.
No hidden-busy waiting-sheet or clean-resume claim follows from them.

![Visible publishing sidebar Quit](R12-check/round3-window-publish.png)
![Visible installing sidebar Quit](R12-check/round3-window-install.png)

- **F-1:** A/B paused, flip the first byte of Alpha's existing provider
  object while preserving length and exact mtime. New C rejected it and
  had no live Alpha. Resume only A: object repaired to
  `883CD60D456F10CD9A2747AFEA3FEA4667B2D7284FFF118DB75DDAF029193EE7`,
  C converged, publisher's immutable source records **3 → 3, 0 changed**.
  Raw: `round3-source\repair-result.json`.
- **v0.3.3:** candidate A2 version 1.1 reached the released old D; old D
  version 1.2 reached candidate A2. Both main and TOC hashes matched.
  Raw: `round3-source\compat-results.jsonl`. This is two operations, not
  a repeat of the complete six-operation matrix.
- **Memory:** GUI-hide preparation failed before sampling. The supported
  fallback stopped only the owned A PID and relaunched this same release,
  existing owner-size state/install/provider, with **`--start-hidden`**.
  After five seconds, 1,872 native EX2 samples over 60.293 s recorded
  **54,784,000 B = 52.25 MiB peak private working set**, zero visible
  samples. Private commit was 82,186,240 B, working set 93,097,984 B
  (different metrics, not the private-resident limit). Final child
  enumeration was empty; other lab computers are not application helpers.
  This is a hidden-start sample, **not** a post-GUI-use peak, continuous
  descendant trace or long soak. Raw: `round3-owner\memory-A.csv` and
  `memory-A-summary.json`.

### Additional matched timing pair

Fresh providers/members and empty initial peer destinations; same initial
source `round2-owner\A` in both sequential released-EXE runs. Only its
same-root hash cache was seeded into the new A states; membership and
provider-verification caches were not reused. Source inspection was warm
(both first passes logged 144,784 cached file uses, zero reads).
These are native **whole-pass** timings, excluding onboarding inspection,
not cold-start timings or a statistical performance conclusion.

| Whole-pass phase | v0.4.0 ms | ec61564 v0.4.1 ms |
|---|---:|---:|
| First publish | 96,861 | 89,521 |
| Peer first apply | 423,385 | 430,413 |
| Later single 29-byte inert file addition | NOT RUN | 3,201 |

No-change and forty-small-change comparisons were not repeated in this
round; their earlier measurements retain their original artifact scope.
The small addition deliberately left the add-on version unchanged.
ArkInventory subsequently required an addon-level “can't tell which copy
is newer” choice at A; no automatic small-change peer apply is claimed.

Eight bounded independent readers hashed **all 36,196 files** in each
initial source/peer tree, **3,772,228,582 bytes**, zero mismatches in either
peer. Only the explicitly later 29-byte marker was excluded from that
initial-tree comparison. Its presence only in the source is separately
recorded, not silently treated as convergence. Initial-tree ledger digest:
`b98e9370cde09c7e7e04601b838f0c8cf6dd24c77c47f611ee1c52fa4d22ed18`.
Raw: `round3-independent-peer-hashes.json`, `round3-file-hash-ledger.json`,
`round3-timings.jsonl` and native app logs.

### Round-three handoff

G4's immediate and running-at-Keep orderings now pass, with recoverability
and subsequent sharing observed. G1/G3 spot checks and the unshared-master
headline pass. No new product blocker was established by this worker.
The optional hidden-busy window matrix is still unverified.

Cleanup audited **77 cumulative recorded launches**, zero lab-root flag
violations and zero remaining recorded apps. Only identity-revalidated
owned PIDs were stopped; games had already ended. Main remained clean;
only this evidence appendix and six lab-only PNGs changed in the assigned
worktree. No Cargo/local-build tiers, owner log audit, full historical
matrix, real Dropbox or global filesystem/registry trace were performed.

Local `round3-raw-manifest.json` seals **1,163** evidence files, SHA-256:
`dbc4f197bdd6b7326adbc931a9bbd7a66d69544843ace7e371f624a1a26ba66a`.
Historical seals were not overwritten. Payload trees and mutable OS
profile caches remain excluded; independent payload ledgers cover the
reported byte checks.

Appendix validation: all 21 relative evidence links resolved and
`git diff --check` passed; staged output was limited to this appendix and
the six round-three screenshots.
