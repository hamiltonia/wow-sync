# WoW Sync: product intent and definition of success

Status: approved by the owner at revision `7a2ccdf` on 2026-11-14
(docs/OWNER-DECISIONS.md D-03). **Version 2 (snapshot sync)** approved on
2026-12-01 (D-35, D-36): R-04 to R-10, R-12, the goals, vocabulary and
scenarios were replaced; see
[docs/runs/run-013/SPEC-V2-DRAFT.md](docs/runs/run-013/SPEC-V2-DRAFT.md) for
the reasons. Implementation requires an approved run plan.

## 1. Purpose

The user plays World of Warcraft on several computers and uses CurseForge
primarily to discover, install and update third-party addons. Existing sync is
too opaque: the user cannot confidently explain what changed, who published it,
which computer applied it, or how to recover.

This product should make moving between computers routine and trustworthy.
Users should not perform normal synchronization, diagnosis or recovery with
shell commands. They should understand uncertainty instead of receiving
unjustified "everything is synced" messages.

### Goals

| ID | Intent | Success looks like | Implemented through |
|---|---|---|---|
| G-01 | Follow the user across computers | Saved add-ons and changed settings reach every computer automatically when safe; each computer reports what it applied | R-03, R-04, R-05, R-06, R-12 |
| G-02 | Keep it simple and understandable | One current snapshot per game version; the user can always see who saved it, when, and what each computer has | R-02, R-05, R-06, R-07, R-12 |
| G-03 | Preserve recoverability | A short configurable history and a local backup make every sync undoable; conflicts never lose a copy | R-08, R-09, R-10, R-11 |
| G-04 | Stay unobtrusive and usable | Low idle cost, useful notifications, clear status, and complete GUI workflows | R-12, R-13, R-14 |
| G-05 | Be a credible public product | Explicit platform claims, real provider tests, privacy, honest unsigned distribution and maintainable releases | R-01, R-02, R-15, R-16 |
| G-06 | Be reproducibly agent-built | A fresh orchestrator can discover intent, assign bounded work and obtain independent evidence without relying on chat memory | E-01, E-02, E-03, E-04, E-05, E-06, E-07, E-08, E-09 |

These goals are not satisfied by compilation, a rendered window, green unit
tests alone, or a worker reporting that it is done.

## 2. Scope, constraints and vocabulary

The first release is public and the source is MIT-licensed. Application
implementation is Rust with a GPUI interface. No permanent duplicate PowerShell
business-logic engine is intended. Platform tooling may still be used for
bootstrap, packaging or testing.

- **Variant:** a distinct WoW client type/build family or installation context.
- **Sync group/profile:** an explicitly enrolled logical collection across
  computers for a particular variant. A display name is not proof of identity.
- **Addon:** a logical third-party addon package, which may contain multiple
  folders or associated saved-variable files. A folder name alone is not always
  sufficient identity.
- **Settings:** third-party addon saved state, including applicable account-wide
  and character-specific data. WoW's own UI/cloud-sync state is excluded.
- **Add-ons snapshot:** one archive of a computer's `Interface\AddOns`
  folder for one variant, created by **Save add-ons**.
- **Settings snapshot:** one archive of the variant's `WTF\Account` folder
  (R-04 exclusions). Each records the add-ons snapshot it was taken with
  (its **link**) and the settings snapshot it started from (its **parent**).
- **Current:** the newest snapshot of each kind in the group; every computer
  converges to it.
- **Base:** per kind, the snapshot this computer last applied or published.
  Local change detection compares against it.
- **Local backup:** a copy kept on this computer of what an apply replaced.
- **Confirmed:** a computer has reported the applied state, not merely observed
  files in Dropbox.
- **Ready:** required local bytes and metadata are complete, verified and stable;
  WoW activity, an unresolved decision or another safety condition does not
  prohibit the operation.
- **Recovery point:** a retained snapshot (with its linked add-ons) or a
  local backup.

The architecture, container/database format, protocol, libraries, scheduling
mechanism and worker-model matrix are not prescribed by this product spec.
Technical decisions must demonstrate how they satisfy the intent.

## 3. Product requirements

### R-01: Supported product and deployment

Support Windows 11 x64 and ARM64, and macOS Apple Silicon and Intel. Support the
current and previous vendor-supported major/feature releases, retaining the
previous release for at least six months after a new release. Keep a dated,
explicit supported/tested matrix; do not imply support for vendor-unsupported
OS releases or architectures never executed.

Reference computers are reasonably new, have at least 16 GB RAM, typically
32 GB, and at least 1 TB storage. A discrete GPU is not required. Storage capacity
does not imply SSD performance; representative hardware/data must be measured.

Initial public builds may lack publisher signing/notarization, with clear,
accurate installation warnings. Do not advise globally disabling OS protections.
Future signing is not a blocker for the first release, but artifact integrity,
provenance and install/uninstall behavior still need evidence.

### R-02: Variant, installation and identity isolation

Account for all installed WoW variants, with explicit enrollment of test/PTR/beta
clients. Retail, progressing Classic and other side-by-side clients must not
share code/settings merely because addon names or directory labels match.

The owner identifies "Forever" as a separate newer installation, not Classic
Era. Its actual product/build metadata requires verification. An unfamiliar
client can be enrolled through a guided explicit identity and scope confirmation;
do not require an app update merely because its name is unknown. No transfer may
occur until identity, addon/settings layout and safe scope are confirmed.
User-entered naming alone does not validate an unsupported layout. Never guess
a mapping to another variant or copy across clients as a discovery mechanism.

Follow matching account and character identities across computers. Do not copy
between different identities automatically. Cross-identity migration is not a
first-release goal. Users must be able to see the variant/group/identity context
before a consequential operation.

### R-03: Enrollment and Dropbox prerequisites

Require the Dropbox desktop client. Guide users through selecting their shared
location, establishing a group, identifying computers and keeping required data
available offline. There is no settings master; any computer can save (R-05).

Find game installations on every local drive and from the game launcher's own
record. When none is found, say so and let the user choose the folder; a chosen
folder still goes through guided identity and scope confirmation (D-29).

Explain the effects of setup consent: automatic settings sharing, and
replacement of this computer's add-ons and settings by the group's current
snapshot. After consent, joining applies the current snapshot automatically,
keeping the replaced local data in a local backup. Joining never publishes
the joining computer's add-ons; that needs **Save add-ons**.

Support diagnosis of unavailable/online-only data, missing permissions, moved
paths and another local writer. Do not claim that requesting offline availability
means downloading/validation has completed.

Provide a GUI **Remove computer** action for a permanently removed or replaced
computer. Stop listing it as one the group waits for, keep its history, and
ignore its status until it explicitly re-enrolls.

### R-04: What is synced

Per variant and group, sync two things:

- **Add-ons:** the whole `Interface\AddOns` folder. Added, changed and removed
  folders follow the snapshot exactly (mirror semantics). The app does not
  judge versions, `.toc` metadata or game compatibility (D-21: a sync tool,
  not add-on police).
- **Settings:** the `WTF\Account` folder, mirrored the same way, excluding
  `*.bak`, `*.old` and WoW's own server-synced cache files
  (`config-cache.wtf`, `bindings-cache.wtf`, `macros-cache.txt`).
  `WTF\Config.wtf` (per-machine graphics) is not synced (D-36 Q13-1).

There is no per-add-on scan, ordering, saved-variable ownership analysis or
per-add-on decision. The user is responsible for a correct add-on setup; the
app copies what is there. A missing Dropbox file, incomplete join or
temporary failure is never treated as a deliberate removal.

### R-05: Saving add-ons (manual)

**Save add-ons** is available on every computer, in the window and the tray.
It creates one add-ons snapshot and one settings snapshot linked to it; both
become current for the group. Add-ons are never saved automatically. When
this computer's add-ons differ from its base, show "Add-ons changed here —
not saved" with the button. If two computers save close together, the newest
completed save is current; the other remains in history and the user is told.

### R-06: Settings sync (automatic)

After WoW closes (a completed play session) and at start, quietly check
whether `WTF\Account` differs from its base. If so, publish a settings
snapshot linked to this computer's current add-ons snapshot, with the base as
its parent. Do not publish an incomplete or in-progress session write.

Another computer applies a newer current settings snapshot automatically when
WoW is not running there, its own settings have not changed since its base,
and the linked add-ons snapshot is applied there or is applied first in the
same operation. Settings are never merged.

### R-07: Linking add-ons and settings

A computer never ends with settings applied over add-ons other than the
linked ones. Applying a settings snapshot whose link differs from the
installed add-ons first applies the linked add-ons snapshot, then the
settings, as one operation. Pruning never removes an add-ons snapshot that a
retained settings snapshot links to.

### R-08: Conflicts

- **Settings conflict:** this computer and the group both have new settings
  since the common base. Publish this computer's copy as a snapshot too, so
  both are in history, then ask which to keep (the newer is preselected).
  Apply nothing until the user chooses. Other variants continue.
- **Unsaved add-ons:** a new add-ons snapshot arrives while this computer has
  unsaved add-on changes. Ask before replacing: use the shared add-ons (the
  local copy goes to the local backup) or save this computer's instead.
- **A save replaces unshared settings:** before applying a newly saved
  add-ons snapshot and its linked settings, publish this computer's
  unpublished settings as a snapshot linked to the old add-ons. The save then
  wins, and the user is told how to restore the older settings.

A timestamp alone never decides between two intentional settings copies.

### R-09: History, retention and rollback

Keep the newest **3 add-ons** and **5 settings** snapshots per variant by
default, configurable in Settings (minimum 1) (D-35). Pruning skips add-ons
snapshots linked from retained settings snapshots and snapshots involved in an
unresolved conflict; show those as temporary exceptions.

History lists snapshots (kind, computer, time, size, link). **Restore**
publishes the chosen settings snapshot with its linked add-ons as the new
current state for all computers; offline computers follow it when they return
because it is newer. A restore is recorded and can itself be undone.

Each computer keeps a local backup of its last **2** replaced states (add-ons
and settings) with an **Undo last sync on this computer** action (D-36 Q13-3).
These backups live in a `.wowsync` folder inside each game version's folder and
are removed when the computer leaves the group (unless an interrupted update
still needs them); Settings shows their size.

### R-10: Storage, integrity and moving from v0.4

- Each snapshot is one compressed archive plus at most one small description
  file; each computer has one status file. No per-file objects.
- Publish atomically: write under a temporary name, rename when complete,
  then write the description with size and hash.
- Apply only a complete archive whose hash matches. Extract into staging and
  swap folders in only after extraction succeeds. A partially delivered
  archive is "waiting for Dropbox", never applied.
- A computer upgrading from v0.4.x keeps its group, variant and name without
  re-running setup. v0.4 per-file data in Dropbox is left untouched; the user
  may remove it later with an explicit action, never automatically (R-16).
  Until the group's first add-ons snapshot exists, every computer shows "No
  snapshot yet — press Save add-ons on the computer whose add-ons are right"
  and applies nothing.

### R-11: Safe operation and recoverable failure

Never apply game-file changes while WoW is running. An updater may remain open
when its work has finished and the files are stable. Do not kill game/updater
processes, inject into the game or bypass its protections.

Design and test launch-during-transfer races, unstable sources, interrupted
sessions, application/OS crashes, storage exhaustion and failed restoration.
Quiescence must be revalidated at consequential points, not checked only before
a long staging operation. Unsupported guarantees must be escalated honestly.

Validate scope, integrity and complete intended content before replacement.
Prevent overlapping local writers. A failure must leave intact/recoverable
prior data and an accurate recovery state; it must not report success for a
partially applied collection.

Do not execute addon code, saved-variable Lua, legacy CMD metadata or remote
payloads to discover or validate them. Prevent traversal, unsafe links, identity
confusion and unintended writes outside explicitly authorized locations.

### R-12: Truthful status, provenance and audit

Prioritize this computer's state: up to date (with which snapshot, from which
computer, when), syncing (only while a real change is saved or applied),
waiting for WoW to close, waiting for Dropbox, needs your choice, or error.
Quiet background checks never change the headline or tray.

Show each computer's applied add-ons and settings snapshots and when it last
reported. Never count an offline or stale report as current. Distinguish a
publication, locally available shared data, local application and a
computer's own report.

Activity lists saves, applies, conflicts and their choices, restores, backups
and failures with computer and time, plus the next corrective action. Audit
records must not leak private settings into telemetry.

### R-13: Tray, GUI, notifications and application updates

Provide a polished, consistent cross-platform utility respecting normal OS
window and interaction conventions. It remains available in the tray, with
clear pause/quit behavior and understandable startup control. Closing a window
must not misleadingly appear to stop an agent that continues working.

Setup, ordinary use, conflict handling and all supported recovery work through
the GUI. An optional advanced CLI must not be a hidden requirement or duplicate
the domain engine.

Require keyboard operation, visible focus, scaling/high-DPI and themes. Test
screen-reader feasibility early; any release limitation requires explicit owner
approval rather than silent omission.

Send one grouped summary per applied snapshot; actionable problems are
separate. Defer nonurgent notifications while gaming and avoid repeated alerts
about an unchanged condition.

Initially notify about new application releases and guide manual download/install.
Automatic application replacement is not a first-release requirement.

### R-14: Performance and responsiveness evidence

Approved initial gates:

| Measure | Requirement |
|---|---|
| Idle background memory | At most 100 MiB aggregate private resident memory for all app-owned background processes |
| Stretch goal | 50 MiB idle background memory; failure of this stretch alone is not a release failure |
| GPU allocations | Report separately; do not hide integrated-GPU or renderer costs |
| Ready-change reaction | Start necessary safe synchronization within ten seconds of readiness |

Memory measurements include steady background operation after startup and
after opening/closing the interface, not only an artificially pristine process.
Do not offload work to uncounted helpers to pass. Use locked release builds,
repeatable workloads and disclosed platform-specific measurement definitions.

The reaction gate excludes external Dropbox delivery time, powered-off clients
and legitimate safety blockers. It measures beginning useful safe reconciliation,
not falsely declaring transfer complete before validation.

CPU, working-mode memory, startup, interaction, throughput and long-run budgets
must be proposed after early measurements and approved before becoming release
gates. Do not quietly use earlier suggested numbers as approved targets. Measure
background impact during play and bound work/queues/storage; no unbounded growth
or unexplained resource consumption is acceptable.

The quiet idle check runs every 60 s by default plus on file-watch events and
WoW closing (D-36 Q13-2). It compares sizes and modification times with the
base record and does no hashing when nothing changed. Archiving and
extraction stream data and never hold whole archives in memory.

### R-15: Privacy, security and consent

Anonymous crash/performance reporting is on by default with a clear opt-out.
Make the policy discoverable before first transmission and verify that opting
out actually stops reporting. Anonymous is a property to demonstrate, not a label.

Default reports must not contain account/character/computer names, private paths,
saved settings, addon contents, credentials or stable identifiers that defeat the
anonymity claim. Do not upload unrestricted memory dumps or arbitrary error text.
Use a documented minimal schema, validate/redact locally, and fail closed.

Document provider handling of unavoidable transport metadata and applicable
consent/legal constraints. If the chosen service cannot meet the contract,
request an owner decision rather than weakening privacy silently. New paid
services or credential access need separate approval.

Diagnostics remain useful locally. Any support export must be explicitly
requested, reviewed/redacted and bounded. Dropbox group members can access
shared data; disclose that trust boundary. Integrity checking is not a claim
that third-party addon code is malware-free.

### R-16: Distribution, compatibility and supportability

Publish supported installers/packages, version and provenance information,
integrity checks and honest unsigned-installation guidance. Demonstrate install,
upgrade notification, normal shutdown and uninstall without silently deleting
recoverable user data.

Keep a clear protocol/application compatibility policy. Unknown or incompatible
shared data must not be silently overwritten or treated as an empty collection.
Explain when a manual app update or other intervention is required.

Guide migration from older sync tools and prevent known competing local writers.
Do not automatically execute/delete old scripts, archives or tasks. Existing
PowerShell behavior is a reference, not the new protocol or acceptance authority.

## 4. Representative user scenarios

1. The desktop updates add-ons in CurseForge and presses **Save add-ons**. The
   laptop applies the add-ons and linked settings when WoW is closed there.
   Both show the same current snapshot.
2. The user plays on the laptop and closes WoW. Its settings publish
   automatically; the desktop applies them when idle.
3. Both computers played offline. The second to sync sees a settings conflict,
   keeps both copies in history and asks which to keep.
4. A save breaks something. The user restores yesterday's snapshot from
   History. Every computer, including one that was offline, ends on the
   restored add-ons and their linked settings.
5. The laptop updated add-ons but did not save, and a desktop save arrives.
   The laptop asks before replacing its add-ons.
6. WoW is running on the laptop. Nothing is applied there until it closes.
7. Dropbox has delivered only part of an archive. The laptop waits and applies
   it once it is complete and its hash matches.
8. A computer upgrades from v0.4.1. It keeps its group, shows "No snapshot
   yet" until the first save, and leaves the v0.4 data alone.
9. A computer is unused for weeks. Its last report stays visible but is never
   described as current. A computer is retired with **Remove computer**; its
   history stays.
10. A newly installed client is unfamiliar. Guided enrollment confirms its
    identity and safe scope before it participates, without conflating it with
    another side-by-side installation.

Each scenario needs observable evidence in [ACCEPTANCE.md](ACCEPTANCE.md).

## 5. Definitions of success

### User-scenario success

The owner can complete the representative week across computers without routine
commands, guesswork or hidden settings propagation. The owner understands current
state at a glance and can drill into causes/actions. The owner approves both the
early rendered prototype and the release candidate after real GUI task evidence.

### Code success

The installed application satisfies the requirements under positive, negative,
interrupted and reordered scenarios. Safety is checked independently of the
implementation's own assertions. No release-critical case is silently skipped.
Core behavior is testable without rendering a UI; GUI, background operation and
optional CLI do not become independent implementations of policy.

### Project success

A clean checkout can bootstrap and verify using documented, reproducible steps.
A fresh agent can locate authoritative intent, current work, permissions and
evidence without the original chat. The Opus 5.5 orchestrator stays within
approved role/model/resource boundaries and only claims what independent
evidence establishes. See [ENGINEERING.md](ENGINEERING.md).

### Public-release success

The supported OS/architecture claims are backed by runtime evidence and real
Dropbox end-to-end testing on Windows and macOS. Required GUI, privacy,
performance, recovery, packaging and documentation gates pass. Approved
screen-reader limitations are disclosed. The owner accepts the release candidate
and separately authorizes public publishing.

## 6. Non-goals

- Addon discovery, provider downloads or automatic CurseForge replacement.
- Synchronizing WoW's server-synced cache files, per-machine `Config.wtf` or
  arbitrary installation directories.
- Automatic merging of competing saved settings.
- Automatic cross-variant or cross-account/character migration.
- Instantaneous global consistency, proof of delivery to powered-off computers,
  or a Dropbox-local lock that excludes other computers.
- Protection against a compromised trusted Dropbox account, malicious upstream
  addon behavior or every action of other software.
- Automatic application self-updating in the first release.
- Linux in the first release.
- Per-add-on version ordering, per-add-on settings authority, explicit
  per-add-on pushes or group-wide rejection of individual add-on releases
  (removed in version 2).
- Reproducing the legacy scripts' 7-Zip/admin-shell dependency, confusing
  switches or missing history and backups.

## 7. Mandatory feasibility decisions

Before large implementation investment, produce evidence and a recommendation for:

- GPUI/tray lifecycle, reopening, accessibility, idle cost and all four architectures.
- Authoritative variant/install identity, including verification of "Forever."
- Snapshot archive format: create/extract time, size, memory and safety on
  representative data (run-013 R13-spike).
- Session completion, updater stability and game-launch-during-operation races.
- Snapshot linking, conflict detection and safe retention.
- Real Dropbox cloud-file states and filesystem differences on both OSes.
- Measured remaining performance budgets and representative datasets.
- Anonymous reporting schema/service and compliant data handling.
- Reproducible packages and truthful unsigned installation paths.

An infeasible approved requirement is a blocker for an owner decision, not a
reason for an agent to silently change frameworks, drop a platform, omit a test
or call the requirement complete.

## 8. Review status and unresolved implementation decisions

The interview defines product intent; it is not acceptance of an application
that has not been built. The complete specification bundle remains for owner
review. Approval is recorded against a particular revision, separately from
run budgets, prototype acceptance and public-release authorization.

The following are deliberately not silently fixed by this draft:

- Product/repository name and public distribution channel.
- Approved worker-model table, actual available runtime models and each run's
  numerical resource limits.
- Native test machines/accounts and current dated OS/architecture support matrix.
- Actual addon collection sizes, reference datasets and remaining measured
  performance budgets.
- Official identity/layout evidence for "Forever" and unknown-client enrollment.
- Protocol, durable decision semantics, snapshot association/storage format and
  compatibility handling sufficient to implement the confirmed behavior.
- Screen-reader feasibility and any explicitly approved release limitation.
- Telemetry schema/provider, transport-data policy and legal/consent review.

These are assigned feasibility/design obligations with evidence and escalation,
not blanket authority to ask the owner to invent technical implementation details.
Choose ordinary implementation details within approved intent; seek approval
when the evidence requires a product, scope, permission or budget change.
