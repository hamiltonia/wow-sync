# Run 012 decisions for owner review

Judgment calls made during run-012, under D-34. Each one can be reversed
unless marked otherwise.

| ID | Date | Decision | Rationale | Reversible |
|---|---|---|---|---|
| OD-01 | 2026-11-28 | Publish trusts a present provider object when its size matches, backed by a bounded verified-object cache; rehash only after a change (M-05 relaxed for the real publisher only). | Q12-1 default; rehashing every object made publishes take minutes. | Yes |
| OD-02 | 2026-11-28 | No "skip unchanged folder" shortcut; the hash cache already avoids reading unchanged files. | Keeps scan correctness simple; scan was already fast. | Yes |
| OD-03 | 2026-11-28 | The tray menu is built once and updated in place. | Rebuilding it with new ids on each progress change could swallow the Quit click. | Yes |
| OD-04 | 2026-11-28 | Quit starts at once and logs each step; a "Finishing" sheet says what it waits for. Apply stops between packages and folders; the item in progress finishes whole. | Safe stop points without partial game-file writes. | Yes |
| OD-05 | 2026-11-28 | The Activity Log tab tails the log file rather than holding a separate in-memory copy. | Shows exactly what is on disk; low memory. | Yes |
| OD-06 | 2026-11-28 | Changing the WoW folder or switching group is blocked while WoW is running. | Same rule as other game-file changes. | Yes |
| OD-07 | 2026-11-28 | An unfamiliar client at a new folder always needs guided confirmation; a switch to a different variant is refused. | SPEC variant and enrollment safety boundaries. | No (safety) |
| OD-08 | 2026-11-28 | Changing the provider folder accepts only the same group and enrollment id and never creates a group. | Prevents accidental forks or new groups. | Yes |
| OD-09 | 2026-11-28 | Leaving a group archives group-scoped local files instead of deleting them. If enrolling in the new group fails after retirement, the computer stays retired and setup can resume. | Recoverable, no silent data loss. | Yes |
| OD-10 | 2026-11-28 | The runtime does not write quit progress into History; the app sends it to the log file. | Avoids flooding History. | Yes |
| OD-11 | 2026-11-28 | An unfamiliar WoW folder and every group switch need two guided ticks (identity, add-on scope) before Confirm is enabled; they reuse the setup wording and are never pre-ticked. | SPEC guided-enrollment rule; a switch enrolls. | No (safety) |
| OD-12 | 2026-11-28 | A cross-variant switch is refused in the app as well as in the runtime, with no confirm button. | Defence in depth at a safety boundary. | No (safety) |
| OD-13 | 2026-11-28 | Publishing progress keeps pass-wide file counts and labels them "in this pass" next to the current add-on name. | The count was correct but read as per add-on. | Yes |
| OD-14 | 2026-11-28 | The log tail detects a replaced log by size and first 64 bytes. | Cheap; the remaining edge case is documented. | Yes |
