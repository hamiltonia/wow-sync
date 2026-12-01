# Acceptance contract

Status: proposed verification contract for review with [SPEC.md](SPEC.md).
Version 2 (snapshot sync, D-36, 2026-12-01) replaced A-03, A-04, A-06,
A-10 to A-20, A-25, A-26 and A-45, retired A-07 to A-09 and A-48, and added
A-49 to A-52.

## Evidence rules

Every acceptance case has a named independent verifier, environment, actual
command/task sequence, observable expected result and retained evidence. Tests
must validate user intent, not merely check that source contains particular text.

Required cases cannot disappear through zero-test runs, ignored tests,
platform filters, mocked UI, missing credentials or "could not reproduce"
without the missing gate being visible. Simulation and real-provider evidence
are complementary, not interchangeable.

Each change links to requirement and scenario IDs. Verify complete supported
flows, not a happy-path proxy. A screenshot is not proof that its button works;
a method-level test is not proof that the installed app can recover.

## Product acceptance scenarios

| ID | Requirements | Scenario and observable success |
|---|---|---|
| A-01 | R-01, R-02, R-13 | Install/enroll on every declared OS/architecture combination. The real app opens, remains available in the tray, hides/reopens its window, quits explicitly and exposes startup controls without a terminal. No discrete GPU is required. |
| A-02 | R-02 | Enroll multiple side-by-side production/test variants, including an independently verified fixture for the owner's "Forever" installation. Same-named addons/settings never cross variant boundaries. Unknown metadata is not relabeled as Classic Era. |
| A-03 | R-02, R-04 | Use matching and different account/character identities, including case/Unicode differences. Account folders mirror as-is between computers; nothing is copied or renamed across identities, and excluded WoW cache files and `Config.wtf` remain untouched. |
| A-04 | R-03, R-04, R-09 | Join with existing local add-ons/settings and explicit setup consent. The group's current snapshot applies automatically; replaced local data is in the local backup and restorable. Joining never publishes the joining computer's add-ons. |
| A-05 | R-03, R-11 | Use hydrated and unavailable cloud files/directories, offline Dropbox, moved roots, denied permissions and a competing local writer. State is accurate, protected paths remain untouched, and pending data is not read as complete. |
| A-06 | R-04, R-05, R-12 | Add, update and remove add-on folders on one computer and press **Save add-ons**. Other computers apply it; their `Interface\AddOns` matches the snapshot exactly (mirror), and the linked settings apply with it. Origin computer and time are visible; reports follow application. |
| A-07 | (retired) | **Retired in v2 (D-36):** per-add-on ordering/identity no longer exists; the row is kept so ids stay stable. |
| A-08 | (retired) | **Retired in v2 (D-36):** per-add-on ordering/identity no longer exists; the row is kept so ids stay stable. |
| A-09 | (retired) | **Retired in v2 (D-36):** per-add-on ordering/identity no longer exists; the row is kept so ids stay stable. |
| A-10 | R-04, R-09 | Remove an add-on and save. It and its saved variables disappear on other computers. Restoring the earlier snapshot from History brings both back everywhere. |
| A-11 | R-06 | Finish play sessions with settings changes. A settings snapshot publishes automatically after WoW closes, linked to the current add-ons, never mid-session; repeated writes during play create no extra snapshots. |
| A-12 | R-06, R-07 | A newer settings snapshot arrives on a computer with unchanged settings. It applies automatically when WoW is closed; if its linked add-ons differ, those apply first in the same operation and settings never land over unlinked add-ons. |
| A-13 | R-08 | Both computers change settings offline. Neither copy is lost or merged: both are in history, the GUI asks which to keep (newer preselected), nothing applies before the choice, other variants proceed. |
| A-14 | R-08 | A save arrives on a computer with unsaved add-on changes: the GUI asks; both choices behave as described and the replaced copy is in the local backup. A save arrives on a computer with unpublished settings: those settings are first published linked to the old add-ons, then the save applies, and the user is told how to restore. |
| A-15 | R-09, R-12 | Use **Undo last sync on this computer** after an apply; the previous add-ons and settings return. Two local backups are kept; older are removed. |
| A-16 | R-09 | Create more snapshots than the retention (default 3 add-ons, 5 settings; also a changed setting). The newest are kept; pruning never removes an add-ons snapshot linked from a retained settings snapshot, never corrupts the current state, and listed history is restorable. |
| A-17 | R-08, R-09 | Snapshots involved in an unresolved conflict or linked from retained settings survive pruning as visible temporary exceptions and return to target depth afterwards. Low storage yields accurate needs-help behavior rather than destructive pruning. |
| A-18 | R-09 | Restore an older snapshot from History. It becomes current for all computers; an offline computer that returns later ends on the restored state, not its older or newer local copy. The restore can be undone. Other variants are unaffected. |
| A-19 | R-07, R-09 | Restore a settings snapshot whose linked add-ons differ from what is installed: the linked add-ons apply first, then the settings, as one operation; a failure leaves the prior state intact. |
| A-20 | R-06, R-10, R-11, R-12 | Use three independent Dropbox replicas; delay, reorder, duplicate and partially deliver archives and descriptions. Nothing is applied until complete and hash-verified; no stale fallback, false success or accidental deletion. |
| A-21 | R-11 | Start WoW during detection/staging/application attempts; finish a session with delayed writes; keep an updater open but idle and then actively writing. Demonstrate safe blocking, stability handling and race/recovery behavior. No process is killed. |
| A-22 | R-10, R-11 | Inject crash, disk-full, permission failure and restart at durable mutation transitions, including restoration failure. Retained prior data is usable/recoverable; the next start reports/reconciles the actual state without false success. Exercise real temporary filesystem effects, not only mocked calls. |
| A-23 | R-11, R-15 | Supply malicious/malformed payloads, unexpected paths, unsafe links, conflicting cross-platform names and executable-looking Lua/CMD content. No execution, escape, identity mixup or unauthorized write occurs. Valid unrelated data remains intact. |
| A-24 | R-12 | Observe one current computer, one pending update, one long-unused computer and a late acknowledgement. The GUI distinguishes last confirmed state from unknown present state; no group-wide "all current" claim precedes required confirmations. |
| A-25 | R-08, R-12 | Inspect saves, applies, conflicts and choices, restores, backups and failures through Activity and History. A fresh verifier identifies what changed, from which computer, when, and the next action, without internal ids. |
| A-26 | R-13 | Run real GUI setup, Save add-ons, automatic settings sync, conflict choice, restore, undo and error recovery. All supported flows complete without a terminal. Keyboard/focus/scaling/themes work; screenshots are accompanied by interaction evidence. |
| A-27 | R-13 | Generate multiple successful item changes, an actionable conflict and an unchanged persistent condition while gaming. Successful work produces grouped summaries, nonurgent alerts wait, actionable status remains available, and unchanged conditions do not spam notifications. |
| A-28 | R-13, R-16 | A new application release is available. The app honestly notifies and guides manual download/install; it does not perform an unrequested background binary replacement. Unsigned status and upgrade/uninstall effects are accurately explained. |
| A-29 | R-14 | Measure locked release builds on representative supported hardware: background aggregate private resident memory is at most 100 MiB at idle, including after UI use and repeated cycles; report GPU and working peaks separately. No hidden helper offload or long-run growth. |
| A-30 | R-11, R-14 | Make complete safe work ready under controlled conditions and measure actual useful sync start. It begins within ten seconds. Repeat with legitimate blockers to verify accurate waiting and resumption instead of gaming the clock or prematurely declaring completion. |
| A-31 | R-14 | Run the owner-approved post-spike CPU/latency/throughput/working-memory/soak workloads, including normal gaming. Preserve raw measurements and comparisons. A threshold is not changed after a failure without approval. |
| A-32 | R-15 | Capture all default telemetry against a test endpoint with planted private paths/names/settings/secrets and unexpected errors. Only the approved anonymous schema leaves the process. Opt-out stops reporting and does not secretly preserve a send-later queue. |
| A-33 | R-15 | Produce a diagnostic export. It is explicitly requested, previewed/redacted, bounded, useful, and contains no unapproved private source data. Provider/IP handling and consent restrictions are honestly documented. |
| A-34 | R-01, R-03, R-11, R-16 | Execute installed-app end-to-end transfers and recovery through real Dropbox on Windows and macOS, with enrolled cross-platform peers and supported cloud-file states. Retain real provenance; simulated tests cannot satisfy this row. |
| A-35 | R-01, R-13, R-16 | Execute platform-specific installed-app/native filesystem/tray/GUI smoke on every claimed architecture and supported OS branch. Build-only or emulated evidence is labeled and cannot silently replace required runtime proof. Missing environments block the corresponding support claim. |
| A-36 | R-03, R-11, R-16 | Exercise incompatible shared data, a stale application, an old competing sync job and path relocation. The app does not overwrite unknown data or execute/delete legacy scripts; GUI guidance supports a safe next action. |
| A-45 | R-03, R-12 | Remove (retire) a computer through the GUI. Its history remains; the group no longer waits for it; its stale status does not reappear as current. Explicit re-enrollment is required for it to participate again. |
| A-46 | R-02, R-03, R-11 | Enroll an unfamiliar side-by-side client through guided identity and safe-scope confirmation. No bytes cross variants before validation; a friendly label is not sufficient proof. An unvalidated layout remains blocked with a useful explanation, while validated enrollment does not require an app update just to recognize a name. |
| A-47 | R-03 | Set up a computer whose game is on a drive letter other than C–F, and one whose game is in a folder no search covers. Setup finds the first from local drives or the launcher's record. For the second, it says nothing was found and offers "Choose folder…"; the chosen folder goes through the normal identity and scope confirmation. A disconnected network drive does not stall setup. |
| A-48 | (retired) | **Retired in v2 (D-36):** per-add-on ordering/identity no longer exists; the row is kept so ids stay stable. |
| A-49 | R-10, R-16 | Upgrade a v0.4.1 lab state. The computer keeps its group, variant and name without setup, shows "No snapshot yet" until a save, applies nothing before it, and leaves v0.4 data in Dropbox untouched. |
| A-50 | R-12, R-14 | Leave the app idle for at least 10 minutes with no changes. The headline and tray never change; idle checks do no hashing and appear only as debug log lines. |
| A-51 | R-10, R-14 | Measure Save add-ons, settings publish and apply on the owner-size lab with the chosen archive format; report times, archive sizes and memory against v0.4.1. The Dropbox file count stays bounded by retention. |
| A-52 | R-05 | Two computers press Save add-ons close together. The newest completed save is current, the other is in history, and the user is told. |

## Project and engineering acceptance

Engineering requirements are defined in [ENGINEERING.md](ENGINEERING.md).

| ID | Requirements | Observable success |
|---|---|---|
| A-37 | E-01, E-02 | A new run records actual Opus 5.5 orchestration, approved role/model matrix and cumulative budget. No worker starts before approval; unavailable required models or exhausted limits stop/escalate rather than silently substituting. |
| A-38 | E-03, E-04 | An independent verifier demonstrates a behavioral test fails for a relevant broken implementation, then passes for the fix. No-op implementations and weakened assertions cannot satisfy the requirement. |
| A-39 | E-04, E-08 | From a clean checkout, documented verification discovers and executes the required scenario set with environment-aware reporting. Missing/skipped required tests fail the release gate rather than producing a misleading green result. |
| A-40 | E-05, E-08 | A fresh worker, given only its work packet and repository, locates authoritative intent, acceptance IDs, boundaries, dependencies and verification commands without original chat. A clean handoff resumes without lost decisions or reset budget accounting. |
| A-41 | E-03, E-06 | Reviewer rejects a seeded private-data upload, instruction-like payload or unjustified dependency/permission change. No agent uses real user data, paid services or new credentials outside approval. |
| A-42 | E-07, E-09 | The independent worker completes real GUI tasks with retained evidence. Owner approves the early prototype and release candidate. Screen-reader limitations and unresolved measurements are not silently excused. |
| A-43 | E-08 | A representative domain change is testable without GUI/network/provider setup and does not require a second policy implementation. Formatting, lint/static checks, dependency/license review, architecture and documentation checks run reproducibly. |
| A-44 | E-02, E-09 | A repeated failure or missing owner prerequisite pauses the run with reproduction/evidence, remaining budget and a precise request. No endless workers, fake validation or unapproved public publish occurs. |

## Coverage and environments

### Deterministic offline layer

Use temporary installations and at least three independent replicas, with
independently controlled delivery/failures. Cover state-machine/property tests,
real temporary filesystem integration, protocol/identity adversarial inputs and
installed-app behavior. Tests must not require private user data or accounts.

### Native platform layer

Maintain a dated matrix of supported OS branches and architectures, exact
hardware/runtime/build identity, native cloud-file/process/filesystem behavior
and real tray/GUI interaction. Cross-compilation is useful but is not execution.

### Real-provider layer

Run real Dropbox scenarios on both Windows and macOS in explicitly provisioned
test accounts/folders. Owner-supplied access is a prerequisite, not something an
agent may invent, scrape or reuse from unrelated contexts. Preserve the
distinction between provider behavior observed and failures induced in simulation.

### Human acceptance layer

The owner sees an early rendered prototype and the release candidate. Supply
actual interaction recordings/screenshots, task outcomes, error paths and known
limits. A mocked prototype must be labeled as such. Agent approval of aesthetics
is not owner usability acceptance.

## Required evidence record

For each applicable case record:

- Case and requirement IDs, source commit, installed artifact/version and build mode.
- Verifier identity/role and actual model where applicable.
- OS/architecture, hardware/data profile, provider mode and prerequisites.
- Exact execution/interaction procedure and actual pass/fail/blocked/skipped status.
- Expected and observed state, including private-data-safe hashes or comparisons.
- Logs, GUI evidence, measurements and reproduction information where relevant.
- Any limitations, approvals, unresolved defects and links to the deciding record.

CI artifacts may expire only under an explicit retention policy that preserves
release decisions and reproducibility. Never commit secrets, raw private settings
or unrestricted user dumps as test evidence.

## Release decision

All mandatory cases and their prerequisites must be accounted for. A failing
or unexecuted mandatory gate is not green because the rest passed. Approved
limitations must be explicit, bounded and consistent with the advertised scope.
Scope changes require owner approval and updated traceability, not a renamed test.

The owner must accept the candidate and separately authorize publication.
