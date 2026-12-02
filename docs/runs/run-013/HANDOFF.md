# Run 013 handoff

Status: **approved (D-36, 2026-12-01). In progress.**

- **Plan:** [PLAN.md](PLAN.md). **Spec:** [SPEC-V2-DRAFT.md](SPEC-V2-DRAFT.md)
  (applied to `SPEC.md` and `ACCEPTANCE.md`; offline verify passed).
- **Packets:** [packets/](packets/). **Decisions:**
  [DECISIONS-FOR-REVIEW.md](DECISIONS-FOR-REVIEW.md). **Usage:**
  [USAGE.md](USAGE.md).

## Task state

| Packet | State | Worktree / branch |
|---|---|---|
| R13-spike | merged (fb2ab4d); tar+zstd L3 chosen (OD-1) | removed |
| R13-engine | merged (81d4649; API 81a07e9); both tiers pass | removed |
| R13-app | merged (ec257fa); both tiers pass | removed |
| R13-fix1 | merged (d693450); both tiers pass | removed |
| R13-review | merged (72e65e9): 1 blocker, 4 major, 9 minor | removed |
| R13-fix2 | merged (d3e74e5); F1–F14 fixed; A-14 bug found and fixed | removed |
| R13-recheck | merged (cc78ec8): fix2 verified; new N1 major, N2–N5 minor | removed |
| R13-fix3 | merged (15e66c5); N1–N5 fixed; both tiers pass | removed |
| R13-check | merged (7cc2bb8): do not release; G1–G6 major; an incident wrote `snap-config.json` into the owner state | removed |
| R13-fix4 | merged (19da476); both tiers pass; G4 hardened but not reproduced | removed |
| R13-check2 | merged: HOLD. G1–G5 fixed (Quit 0.5–1.9 s, retention exact, upgrade path correct, memory ≤ 50.3 MiB, scenarios 1–8 pass). H1 high: invalid `--dev` lab fixture falls back to real WoW/Dropbox discovery (read only). H2: two real `WoW\Data` directory mtimes changed; not attributed to the app, which never writes to `Data`. H3: non-dev quiet timing not run (rule). H4 medium: same-minute snapshot names identical. **Paused for owner: 11 of 12 launches used.** | removed |
| R13-fix5 | merged (6741007), both tiers pass; unit-tested only (launch 12 of 12). H2/H3 accepted (D-37). | removed |
| R13-check3 | merged: PASS (H1, H4, smoke, no outside writes; Quit 426 ms; idle 34.6 MiB); launch 13 per D-37 | removed; lab deleted |


**Run closed.** `v0.5.0` pre-release published (D-36, D-37). Report: [REPORT.md](REPORT.md).
