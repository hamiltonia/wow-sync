# Repository map

Where things live in `hamiltonia/wow-sync`, and how a worker finds its scope.
This map links to authoritative documents; it does not restate them. If this
map and a linked document disagree, the linked document wins; report the
discrepancy (README "Authority and approval").

Maintained under E-08 and A-40. This map records locations, not progress: for
current run state, blockers and next steps read
`docs/runs/<run-id>/HANDOFF.md` of the latest run (run-013: [HANDOFF.md](runs/run-013/HANDOFF.md)).

## Start here

1. [AGENTS.md](../AGENTS.md): agent entry point, roles, easy-to-miss product rules.
2. [README.md](../README.md): status and approval boundaries.
3. [.github/copilot-instructions.md](../.github/copilot-instructions.md): short
   Copilot entry that points back to AGENTS.md.

## Intent, acceptance and engineering contract

| What | Where | IDs |
|---|---|---|
| Product intent, constraints, feasibility questions | [SPEC.md](../SPEC.md) | G-, R-01..R-16, §7 |
| Observable acceptance obligations | [ACCEPTANCE.md](../ACCEPTANCE.md) | A-01..A-46 |
| Roles, budgets, evidence, repository contract | [ENGINEERING.md](../ENGINEERING.md) | E-01..E-09 |
| Owner decisions, model policy, run limits, data scope | [docs/OWNER-DECISIONS.md](OWNER-DECISIONS.md) | D-01.. |
| Architecture overview (snapshot model; status stated in the file) | [docs/ARCHITECTURE.md](ARCHITECTURE.md) | — |
| Direct third-party dependencies: licence, maintenance, need | [docs/DEPENDENCIES.md](DEPENDENCIES.md) | E-06 |

Data-access scope (Dropbox, WoW installation) is defined only in
OWNER-DECISIONS D-08, D-09 and D-14. Read those before touching any path
outside the repository.

## Runs, packets, evidence

Run state lives under `docs/runs/<run-id>/` (D-06). Each run has the files
below. Run-013 is the active run; the latest closed run is run-012.

| What | Where (run-013) |
|---|---|
| Approved run plan (phases, packet table, spikes, stop conditions) | [PLAN.md](runs/run-013/PLAN.md) |
| Current state and resume point for a fresh orchestrator | [HANDOFF.md](runs/run-013/HANDOFF.md) |
| Run report | written at close; latest: [run-012 REPORT.md](runs/run-012/REPORT.md) |
| Cumulative AI-credit and model usage ledger | [USAGE.md](runs/run-013/USAGE.md) |
| Work packets, one per worker | [packets/](runs/run-013/packets/) |
| Worker and verifier evidence, one file per packet | [evidence/](runs/run-013/evidence/) |

### How a worker finds its scope

1. Your packet is `docs/runs/<run-id>/packets/<packet-id>.md`; its ID is in your
   assignment and in the PLAN.md packet table. The packet is authoritative for
   your owned writes, checkout, dependencies, commands and stop conditions (E-05).
2. Work only in the worktree and branch named in the packet, conventionally
   `D:\GitHub\wow-sync.worktrees\<packet-id>` on `run<NNN>/<packet-id>`
   (PLAN §4).
3. Write your report to `docs/runs/<run-id>/evidence/<packet-id>.md`, using the
   status vocabulary pass/fail/blocked/skipped/not run (E-04).
4. Commit with the prefix and trailer your packet specifies. Do not push or
   merge; the orchestrator integrates after independent verification (E-05).

## Verification

[docs/VERIFY.md](VERIFY.md) is the authority for prerequisites, commands, tier
meanings and how to add a required case. This table only says where things are.

| What | Where | Owning packet |
|---|---|---|
| Verification guide | [docs/VERIFY.md](VERIFY.md) | [P1-verify](runs/run-001/packets/P1-verify.md) |
| Entry point `cargo xtask verify --tier offline\|native\|provider\|all` | [xtask/](../xtask/), alias in [.cargo/config.toml](../.cargo/config.toml) | P1-verify |
| Required-case inventory (case IDs to tests and tiers) | [tests/required-cases.toml](../tests/required-cases.toml) | P1-verify |
| Dependency/license policy for `cargo deny` | [deny.toml](../deny.toml) | P1-verify |
| Verifier report output | `target/verify/report.json` (generated, not committed) | P1-verify |
| CI workflow | [.github/workflows/ci.yml](../.github/workflows/ci.yml) | [P1-ci](runs/run-001/packets/P1-ci.md) |
| Build-only spike workflow (not product CI) | [.github/workflows/spike-gpui.yml](../.github/workflows/spike-gpui.yml) | [S-gpui](runs/run-001/packets/S-gpui.md) |

What was actually executed, where and with what result is recorded per packet
under `docs/runs/<run-id>/evidence/` (run-001: [evidence/](runs/run-001/evidence/)),
not here.

## Code

| What | Where |
|---|---|
| Pinned toolchain and targets | [rust-toolchain.toml](../rust-toolchain.toml) |
| Cargo virtual workspace, members, shared package metadata | [Cargo.toml](../Cargo.toml), [Cargo.lock](../Cargo.lock); members change only via owning packets |
| Snapshot engine: variant identity, setup and groups, snapshots, save/apply/restore, service | [crates/wow-sync-snap/](../crates/wow-sync-snap/); modules in [ARCHITECTURE.md](ARCHITECTURE.md) §3.1; `examples/snap_lab.rs` is the synthetic-data lab |
| Verification tooling (not product code) | [xtask/](../xtask/) |
| `spikes/` run-001 feasibility spikes, each its own Cargo workspace (not product code) | [spikes/](../spikes/); see Spikes below |
| Platform adapters (filesystem, process, provider) | [crates/wow-sync-adapters/](../crates/wow-sync-adapters/) |
| GPUI shell (tray, window, pages) and its pure view-model `model` | [crates/wow-sync-app/](../crates/wow-sync-app/) |
| Removed in v0.5.0 (SPEC v2, D-35/D-36): `wow-sync-core`, `wow-sync-runtime`, `wow-sync-proto`; their history is in git (for example `git show 195d95e:crates/wow-sync-core/src/variant.rs`) and their retired required cases in [tests/RETIRED-CASES.md](../tests/RETIRED-CASES.md) | - |
| macOS owner build, bundle, run and memory scripts | [tools/mac/](../tools/mac/); steps in [MAC-OWNER.md](runs/run-004/MAC-OWNER.md) |

## Spikes

Feasibility spikes (run-001 IDs S-gpui, S-mem, S-a11y, S-forever, S-addon,
S-state, S-proc, S-dropbox) live in `spikes/<name>/`, outside the product
workspace, and may be deleted once findings are recorded (PLAN §3, Phase 2).
`spikes/gpui`, `spikes/mem` and `spikes/a11y` were deleted by D-21; their
results remain in the run evidence.
Findings go to the spike's evidence file under `docs/runs/<run-id>/evidence/`.
[ARCHITECTURE.md](ARCHITECTURE.md) maps SPEC §7 questions to these spike IDs.