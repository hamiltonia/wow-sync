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
| OD-15 | 2026-11-28 | (Review F-1) A provider object is trusted without a reread only if this computer checked it before, with the same size and mtime, within 3 days. The record is kept in the state folder (bounded at 200,000 entries) and rechecking is limited to 256 MiB per hour. Anything else is rehashed, and a mismatch is re-uploaded. | Repairs same-size corruption. The first publish after a restart stays at about 3 s. | Yes |
| OD-16 | 2026-11-28 | (Review F-2) After the settings master changes its WoW folder, settings sync pauses until a choice is made. "Use the group's settings" is recommended, with local settings kept as recovery copies. "Share the new folder's settings" needs a second confirmation and is published as a normal revision. | Avoids an unconfirmed group-wide settings overwrite. | Yes |
| OD-17 | 2026-11-28 | (Review F-3) Only Quit stops an apply between add-ons. Read-only lookups do not interrupt a pass. Add-ons left over after a quit are shown as "will be updated on the next sync". | Lookups were cutting syncs short. | Yes |
| OD-18 | 2026-11-28 | (Review F-4) The Log tab replaces the chosen folders with <wow> and <provider>, and other absolute paths with <path>. Older lines in an existing log file are not rewritten. | Privacy when sharing logs. | Yes |
| OD-19 | 2026-11-28 | (Re-review F-1) The recheck sweep also runs on passes with no changes, at most every 10 minutes and within 256 MiB per hour. When another computer reports an add-on as Failed, the publisher re-hashes that whole add-on on its next pass and repairs it. | Repair doesn't wait for something new to publish. Any reported failure triggers a re-hash, which costs one add-on's hashing. | Yes |
| OD-20 | 2026-11-28 | (RR-1/RR-2) A future or unreadable entry in the check cache is distrusted. A damaged settings-source file keeps settings paused. A missing settings-source file can't be told apart from "no choice pending" (known limit). | Fail safe where the state is ambiguous. | Yes |
| OD-21 | 2026-11-28 | (RR-3/FC-1) The log hides account, realm and character folders by their position under WTF\Account. A bare name outside a path is not hidden (known limit). | The app has no list of scanned names. Hiding by position covers paths. | Yes |
| OD-22 | 2026-11-28 | (Check G2) After the user keeps the group's settings, the master's settings epoch is marked clean whenever its live settings match the shared state, so later sessions are shared normally. | Keep had left the master stuck unshared. | Yes |
| OD-23 | 2026-11-28 | (Check G3) Publishing totals are planned before the first object, counting every object checked, including ones already present. The headline reads "N of M files checked". Phases without planned totals say "so far". | The totals used to grow along with the counts, so a pass looked finished too early. | Yes |
| OD-24 | 2026-11-28 | (Check) A "Quit WoW Sync" button is always visible in the sidebar and on the startup and setup screens. Closing the setup window still hides it to the tray. | Window Quit was only reachable from App settings, which is unavailable during a pass. | Yes |
| OD-25 | 2026-11-28 | (Check) The first-publish and first-apply slowdowns from a single trial were judged noise. Medians of 3 matched trials: 88.0 vs 87.7 s and 457 vs 464 s, with apply varying 400–491 s. | Evidence-based; no speed gate changed. | n/a |
