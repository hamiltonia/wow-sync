# Run 013 usage

Ceiling: **15,000 AIU** (D-36). No new work starts at >= 14,000.

Measured with the session-store query from earlier runs (orchestrator and
workers).

| Checkpoint | Cumulative (AIU) | Run-013 so far (AIU) |
|---|---|---|
| Run-012 close | 72,689.7 | (none) |
| Approval, before any worker (2026-12-01) | 73,400.9 | 0 (baseline) |

- After R13-spike merge: 73,674.6 AIU cumulative (run-013 so far: 273.7 AIU, orchestrator session measure).
- After R13-fix1 merge, R13-fix2 started: 75,762.0 AIU cumulative (run-013 so far: 2,361.1 AIU, orchestrator session measure; 6 of 12 worker launches used).
- After R13-check, R13-fix4 started: 77,289.8 AIU cumulative (run-013 so far: 3,888.9 AIU, orchestrator session measure; 10 of 12 worker launches used).
- After R13-fix4 merged, R13-check2 started: see the next entry for AIU (11 of 12 worker launches used).
- After R13-check2 (HOLD), paused for owner: 78,144.0 AIU cumulative (run-013: 4,743.1 AIU, orchestrator-session measure; 11 of 12 worker launches).
- After R13-fix5 merged, paused for owner (OD-8): 12 of 12 worker launches used.
- Run closed after R13-check3 PASS: 78,621.8 AIU cumulative (run-013: 5,220.9 AIU, orchestrator-session measure; 13 worker launches, the 13th approved in D-37).
