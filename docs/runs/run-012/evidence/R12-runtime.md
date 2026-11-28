# R12-runtime evidence

Interface commit: **none** (the interface-first commit for the computer/group operations was not made; see "Not done").

## Baseline (main e176d75, owner-size lab)

Lab: `D:\WoWSyncLab\R12-runtime\` — read-only robocopy of the dev AddOns (36,151 files, 3.51 GB, 113 folders),
driver `crates/wow-sync-runtime/examples/publish_lab.rs`, release build, Windows with Defender real-time scanning.
"Reread" = provider objects fully read and hashed by `ProviderRoot::check_object` during the pass.

| Pass | Baseline | After |
|---|---|---|
| A first publish (35,743 objects) | 97.9 s (reread 0) | 72.1 s (reread 0); upload-bound, noisy (Defender) |
| A no change | 0.38 s | 0.37 s |
| One small add-on changed (2 new objects) | **9.6 s**, reread 35,741 objects / 3,579 MiB | **2.9 s**, reread 0 |
| 40 add-ons changed (143 new objects) | **8.9 s**, reread 35,600 / 3,576 MiB | **3.4 s**, reread 0 |
| A no change again | 0.38 s | 0.36 s |
| B first apply (3.5 GB, apply-time hash verified) | 491 s | not re-run on the fixed build (apply unchanged) |
| B next pass | 0.74 s | not re-run |

Cause: every publish re-read and hashed every already-present provider object (M-05, retry 2).
A first run of the fixed build still reread everything (`after1-bug.out`) because the `Faulty` effects wrapper
did not forward the new `check_published`; fixed in the same run.

## Done

- Fast publishing: `PublishEffects::check_published` (core default keeps M-05), `ObjectRef.size`,
  `ProviderRoot::probe_object` + bounded in-process verified cache; the real publisher reads no bytes of existing objects.
  Wrong length: replaced. Written/hashed by this process and then changed (length or mtime): re-hashed once.
  Apply still hash-verifies every blob. Docs: `publication.md` §4, `tests.md`.
- Progress: publishing events now carry the add-on name, bytes done/total, objects done/total (`PublishProgress::step_for`).
- Empty-name log line: the 25+ aggregate record is now named "36 add-ons: A, B, C, D, E and 31 more" (`changes::names_text`).
- Tests: `provider::tests::probe_trusts_length_but_rereads_after_a_change_and_never_hashes_otherwise`,
  `tracking::tests::publishing_progress_names_the_addon_and_counts_bytes`,
  `changes::tests::many_names_read_as_a_count_and_a_few_names`; section `R12-runtime` in `tests/required-cases.toml`.

## Decisions made

- D-34 Q12-1 relaxes M-05 only in the real publisher; the core default and its test are unchanged.
- Cache policy: no history, trust length; written/hashed here and unchanged, verified; changed, re-hash.
  In-process only (200,000 entries, cleared when full); a restart trusts length again.
- Folder-level skip of unchanged folders was not added; the stat-only probe already brings a small change to ~3 s.

## Not done (open)

- Prompt quit (safe points within 2 s, quit status/log lines).
- Computer/group operations (query, change WoW folder, change provider folder, list groups, switch group).
- Periodic (~10 s) and start/end publish log lines (the runtime has no log sink).
- App side: the log line's empty "what" text for aggregate records (`history_ui::what_text` returns "" for New to New) needs an app change.
- No test through the `Faulty` wrapper; the lab run found the forwarding gap.
- Private working set during publish not measured.
