# Run 012 handoff

State: **implementation started** (D-34). Checkout `D:\GitHub\wow-sync`,
branch `main`. Plan: [PLAN.md](PLAN.md). Packets: [packets/](packets/).

- **Workers:**
  - R12-runtime and R12-app are running in
    `D:\GitHub\wow-sync.worktrees\R12-*`, on `run012/*` branches.
  - R12-review and R12-check start after the merges.
- **Decisions:** [DECISIONS-FOR-REVIEW.md](DECISIONS-FOR-REVIEW.md).
  **Usage:** [USAGE.md](USAGE.md).
- **Next:**
  1. Merge the R12-runtime interface commit, then tell R12-app.
  2. Merge both workers.
  3. Review, dispatch build, and check.
  4. Tag `v0.4.1`.
