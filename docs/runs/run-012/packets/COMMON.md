# Run 012 common packet rules

Authority: SPEC.md, ACCEPTANCE.md, ENGINEERING.md and OWNER-DECISIONS.md
through D-34, which approved [../PLAN.md](../PLAN.md) with its defaults
Q12-1 to Q12-4. Read AGENTS.md first.

Each `R12-*` packet plus this file is the full work packet. Run-011
[COMMON.md](../../run-011/packets/COMMON.md) applies unchanged except as
below; where they differ, this file wins.

- **Worktree:** `D:\GitHub\wow-sync.worktrees\<ID>`, on branch
  `run012/<ID>`.
  - Always use absolute paths into your worktree for every read, edit and
    command.
  - Never write in `D:\GitHub\wow-sync` itself.
  - Before you reply, run `git -C D:\GitHub\wow-sync status --short`. None
    of your changes may appear there.
- **Paths:**
  - evidence: `docs/runs/run-012/evidence/<ID>.md`;
  - labs: `D:\WoWSyncLab\<ID>\`.
- **Commit prefix:** `run012(<ID>):`.
- **Owner-size lab.** Copy the dev add-ons read-only, under the run-011
  COMMON rules:
  - source: `D:\Games\World of Warcraft\_forever_\Interface\AddOns`,
    about 3.3 GB and 102 folders;
  - use them for publish timing on a lab provider root on a local disk;
  - never touch the real `_forever_`, `D:\Dropbox`, `D:\WoWSyncDemo`, the
    owner's state (`%LOCALAPPDATA%\WoWSync`) or any running `wow-sync.exe`
    you did not start;
  - every launch of a built app passes `--dev --install <lab> --state <lab>
    --provider <lab>`. A bare launch writes to the owner's log (run-011
    OD-41).
- **Decisions.** When the plan leaves a choice open, pick the option that
  is safest for user data and least surprising, implement it, and list it
  under "Decisions made" in your evidence, with the alternatives.
- **Tests:**
  - synthetic data only; no Windows-only paths in cross-platform tests
    (macOS CI);
  - each fix or new behaviour gets a test that fails without it, and your
    evidence says you checked that;
  - add a `tests/required-cases.toml` section, and never remove existing
    cases.
- **Version:** R12-app bumps to 0.4.1 and writes `docs/release/v0.4.1.md`.
- **Finish:**
  - run `$env:PATH="$env:USERPROFILE\.cargo\bin;$env:PATH"; cargo xtask
    verify --tier offline`, then `--tier native`, in your worktree;
  - commit your evidence;
  - reply with the SHA, the results and any open issues.
