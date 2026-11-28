# R12-runtime: fast publishing, progress, prompt quit, folder and group operations

Role: implementation, claude-sonnet-5.5. Read [COMMON.md](COMMON.md) and
[../PLAN.md](../PLAN.md).

- **You own:** `wow-sync-runtime`, `wow-sync-core`, `wow-sync-adapters`.
- **Do not edit `wow-sync-app`**, except for compile fixes forced by your
  API changes; report any such edit.

## Step 1: measure first

1. Build an owner-size lab, `D:\WoWSyncLab\R12-runtime\`: a lab copy of the
   dev add-ons, one lab provider root, and two `--state` dirs (computers A
   and B).
2. Drive it headlessly through the runtime API or devkit. Time each of
   these:
   - A's first publish;
   - A's next pass with no change;
   - a pass after one small add-on changes;
   - a pass after about 40 add-ons change a few files each (the owner's
     case: 36 add-ons, +13 ~386 -4 files, 271 KB, 184 s);
   - B's first apply.
3. Record what dominates each time: which calls, how many provider reads
   and bytes reread.
4. Commit a "Baseline" section in your evidence.

Known cause from the owner's log: `RealEffects::stat_object`
(`crates/wow-sync-runtime/src/effects.rs` ~473) calls
`ProviderRoot::check_object` (`crates/wow-sync-adapters/src/provider.rs`
~151). That reads and hashes the whole existing provider copy of every
object that `plan::publish_objects` yields. It yields every eligible folder,
not just the ones that changed.

## Step 2: build

### 1. Fast publishing (D-34 Q12-1)

- Do not reread content-addressed objects that are already present.
  - Accept an existing object at the expected path when its size matches.
  - As a second check, keep a provider-object hash cache keyed by size and
    mtime, built like the AddOns `HashCache` in
    `crates/wow-sync-adapters/src/hash_cache.rs`. It stays bounded and its
    memory is counted.
  - A present object with the wrong size is replaced (write-if-absent
    semantics with recovery), as now.
  - Readers still verify the hash on apply. Keep that, and test that a
    corrupted provider blob is still refused at apply.
- Skip folders whose tree did not change. Two options:
  - skip a folder whose tree record already exists in the provider and
    matches this computer's last published tree; or
  - rely on write order: a folder's blobs are written before its tree, and
    there is no garbage collection, so an existing tree implies its blobs
    existed.
  Pick the safe one, explain it, and test the interrupted case (tree
  missing, some blobs present).
- **Targets on the owner-size lab:**
  - a pass with no change publishes in about 2 s or less;
  - one small change, under 5 s;
  - the 40-add-on case is near the time to upload only the new bytes.
  Report the real numbers either way.

### 2. Progress you can see

- The progress or event stream carries the current step, with counts and
  names:
  - checking: files done of total;
  - uploading: add-on name, objects done of total, bytes;
  - installing: add-on name and source computer;
  - settings steps.
- Update at least every 500 ms while work is happening, and never send a
  flood. The headline or status must not say "Waiting" or offer "Sync now"
  while a pass is running. Expose whatever the app needs.
- Fix the malformed log line `published 36 add-ons (from this computer): ,
  files …`, which has an empty name list. Name up to about 5 add-ons, then
  "and N more".
- Add log lines for long steps: start and end, with counts, and progress
  about every 10 s.

### 3. Prompt quit

- When quit is requested, every long write step stops at the next safe
  point within 2 s. That covers publishing (between objects), installing
  (between files, if safe and resumable; otherwise finish the one add-on),
  settings and recovery.
- Report what quit is waiting for (step, add-on, progress), so the app can
  show it.
- Log these lines:
  - quit requested;
  - waiting for <step>;
  - ready to quit, with the elapsed time.
- Test that quit during a long publish leaves no partial state record, and
  that the next start resumes without re-uploading what was already done.

### 4. Computer and group operations, for the R12-app Settings section

- **Query:** current WoW folder, client variant, provider folder, group
  name and id, this computer's name, and members with their last-seen
  times.
- **Change WoW folder:** validate the new folder with the same identity and
  safe-scope checks as setup.
  - Same variant: keep the group.
  - Different variant: refuse a plain change. Offer joining or creating a
    group for that variant through the existing enrollment.
  - Never move or delete add-ons in either folder.
- **Change provider folder:** look in the new folder for this computer's
  group id.
  - If it is there, switch over; local state and history stay.
  - If it is missing or a different group, refuse with a plain reason.
  - Never create a group silently.
- **List groups** found in a provider folder: name, variant and members.
  This is read-only.
- **Switch group:** leave the current group, following the SPEC rules on
  retirement and re-enrollment, and keep local history and recovery. Then
  do guided enrollment into the chosen group. Look at the existing
  `SliceService::enroll` (`service.rs` ~2324) and the retirement code in
  `wow-sync-core/src/retire.rs` and `authority.rs`.
- If a SPEC rule blocks part of this, stop and report it. Do not
  reinterpret the rule.
- Each operation is a command. Nothing changes until it is called, which
  happens after the user confirms. Each one writes Activity and history
  entries.

### Interface first

Commit only the new types, queries, commands and progress fields first,
with stub or simple bodies that compile. Report that SHA in a message, then
continue. The orchestrator merges it to `main` so R12-app can build
against it.

## Done when

- Every Step 2 item works and is tested.
- The baseline timings are re-measured after the changes on the same lab,
  as a table.
- Memory with the window hidden is ≤ 100 MiB during a long publish on the
  lab. Measure the private working set of a headless or `--dev` run, as in
  earlier runs.
