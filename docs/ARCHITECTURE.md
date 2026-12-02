# Architecture

> **Status: snapshot model (SPEC v2, run-013).** Product meaning lives in
> [SPEC.md](../SPEC.md) and [ACCEPTANCE.md](../ACCEPTANCE.md); this file says
> where that meaning is enforced. The per-add-on sync model of runs 002-012 and
> its crates (`wow-sync-core`, `wow-sync-runtime`, `wow-sync-proto`) were
> removed (D-35/D-36); their design notes under [design/](design/README.md) are
> history. Verification evidence lives under [runs/](runs/).

## 1. Drivers

- One engine decides everything; the GUI renders its status and never decides
  (SPEC R-12, R-13).
- The engine is testable without GUI, network or a real Dropbox: two or more
  synthetic computers share one temp folder (A-43).
- Safety first: variant and account boundaries, a running WoW, and recovery
  are enforced in the engine, not by the caller (R-02, R-11).

## 2. Shape

```text
 GPUI app (wow-sync-app)                       wow-sync-snap
 tray, window, pages, view-model   ──────►   Service (worker thread)
   Backend: commands off the UI thread        └─ Engine: status, save, apply,
   reads StatusSnapshot + ProgressEvent          restore, undo, prune
                                              └─ Setup: enroll, groups, switch
                                              └─ Store: snapshots in the Dropbox folder
                    wow-sync-adapters: Windows file, process and provider access
```

One process. The service ticks about every five seconds with cheap checks
and compares folders with their base about every minute; the UI reads a status
copy that is never blocked by running work.

## 3. Crates

| Crate | Role |
|---|---|
| `wow-sync-snap` | The engine. Platform-light: it uses `wow-sync-adapters` for the OS. No UI. |
| `wow-sync-adapters` | Filesystem (contained roots, links refused, atomic writes), process observation, provider folder, hash cache, update check, local state; `testkit` helpers for synthetic installs. |
| `wow-sync-app` | GPUI shell: tray, window, pages, consent, diagnostics log, updates. `model` is a pure view-model tested without GPUI. |
| `xtask` | `cargo xtask verify --tier offline\|native\|provider` and the required-case inventory ([VERIFY.md](VERIFY.md)). |

### 3.1 `wow-sync-snap` modules

- `variant`, `bpsv`: variant identity (R-02). A verdict from installation
  metadata is a `Verdict`; only `confirm` / `confirm_enrolled` turn it into a
  `ConfirmedVariant`, and an unfamiliar client needs a guided, digest-bound
  confirmation. The identity digest covers product, folder and build, so a
  changed build, folder or product stops an enrolled version.
- `setup`, `discover`: enrollment, groups (create, join, switch), computer
  names, finding Dropbox and WoW read-only. A first setup refuses a group name
  that already exists, so two computers starting together cannot make two
  groups; switching group numbers a new name.
- `archive`, `manifest`, `store`, `desc`, `layout`: a snapshot is a tar+zstd
  archive plus a JSON description per kind (`addons`, `settings`) under
  `<Dropbox>\WoW Sync\<group>\v2\<variant>\`. Archives are verified by hash and
  never extracted outside their target. Computers write status files under
  `computers\`.
- `engine`, `eval`, `ops`: the evaluation pass (`decide`) applies a newer group
  snapshot when WoW is closed, publishes changed settings, raises prompts for
  unsaved add-ons and settings conflicts, and keeps a local backup before each
  swap. Save is manual (R-05). Retention keeps the current snapshot plus
  previous ones (defaults 3 add-ons, 5 settings), never one that retained
  settings link to or an unresolved conflict copy.
- `gate`: WoW-running detection; running blocks every game-file change.
- `status`: `StatusSnapshot`, `VariantStatus`, `ProgressEvent` (files and bytes
  done and total while saving, verifying and extracting, at most four events a
  second) and the prompts the UI shows.
- `service`: the worker. A panic inside it is caught, logged without paths,
  and the engine is reopened from disk; an unreadable saved setup starts
  un-enrolled so setup is offered again.

### 3.2 `wow-sync-app` modules

`app` (window, tray, sheets), `pages` (Overview, History, Computers, Settings,
Log), `model` (headline, progress and computer lines, tray shape), `backend`
(commands off the UI thread; a panicking command reports an error and frees
the buttons), `win` (Windows shell calls), `diag_log`, `log_tail`, `updates`.

## 4. Invariants and where they are enforced

| Invariant | Source | Enforced in | Evidence |
|---|---|---|---|
| Variant isolation; unfamiliar clients blocked until guided confirmation; "Forever" is not Classic Era | R-02, R-03 | `snap::variant`, `snap::setup` | A-02, A-46 |
| Account and character boundaries | R-02, R-04 | snapshot scope in `snap::manifest` (only the synced `WTF\Account` content) | A-03 |
| No execution of imported content | R-11 | archives and records are data; no interpreter | A-23 |
| Path safety | R-11 | `snap::archive` extract guard; `adapters::fs_safe` | A-23 |
| WoW running blocks game-file changes; an idle launcher does not | R-11 | `snap::gate`, checked before every swap | A-21, A-30 |
| Failure leaves recoverable prior data | R-11 | stage, verify, swap with a local backup; undo and restore | A-22 |
| Published is not applied; peers' status files carry their own state | R-12 | `snap::eval` (`ComputerRow`) | A-20, A-24 |
| Retired or removed computer cannot publish until re-enrolled | R-03 | `snap::setup` markers, `snap::engine` | A-45 |
| Background memory at most 100 MiB; sync starts within ten seconds | R-14 | measured, see run evidence | A-37..A-44 |

## 5. Not decided here

Telemetry provider and schema (D-11), macOS runtime, packaging and startup
integration. See [design/questions.md](design/questions.md) for older open
questions and SPEC section 8 for current ones.
