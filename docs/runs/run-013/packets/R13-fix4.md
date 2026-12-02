# R13-fix4: R13-check findings and the owner-state upgrade signal

Role: implementation, claude-sonnet-5.5. Read [COMMON.md](COMMON.md),
[../evidence/R13-check.md](../evidence/R13-check.md) (G1–G6 with
observations), [../evidence/R13-fix3.md](../evidence/R13-fix3.md) and
`SPEC.md` R-07 to R-13.

- **You own:** `crates/wow-sync-snap`, `crates/wow-sync-app`,
  `tests/required-cases.toml`, `docs/release/v0.5.0.md`.
- R13-check tested the build before R13-fix3. Some of its findings may be
  partly fixed already (for example G3, where R13-fix3 added an "Apply the
  group's settings" button). Confirm on current `main` before changing.
- Each fix gets a test that fails without it, under `R13-fix4:*`.

## Must fix

1. **`--help` and `--version`** print to the console and exit, with no
   window and no reads or writes of any state, log or Dropbox folder. (The
   verifier's `--help` opened setup against the default state and wrote
   there; G1.) Unknown flags do the same with an error.
2. **Upgrade on real-shaped v0.4.1 state.** When `--help` ran without
   `--dev` against a real v0.4.1-enrolled computer, the candidate wrote
   `snap-config.json` and then showed **"Set up this computer"**. A-49
   requires an upgraded computer to keep its group without setup. Do not
   read the owner's state. Reproduce from code and from a v0.4.1 state built
   with the v0.4.1 release zip in your lab, with the non-dev paths
   (`--install`/`--state`/`--provider` into the lab but without `--dev`
   where the app allows it). The real v0.4.1 enrollment uses real install
   detection, a Dropbox path from `info.json` and the `_forever_` variant.
   Find every path that writes `snap-config.json` and then still shows
   setup, fix it, and test it. Also make sure that if migration cannot
   complete, it writes nothing (no half config) and says why.
3. **G4: Quit during a save** exits within a few seconds. The save is
   cancelled at the next file or chunk, its temporary archive is removed,
   nothing is published, and the next start does not need cleanup. Same for
   an apply (cancel before the swap; after the swap starts, finish it).
   Test both from the engine API with a large synthetic folder.
4. **G5: pruned link plus unshared settings.** When this computer's
   unshared settings link to add-ons that are no longer kept, publish them
   as a **preserved** snapshot that is never current (visible in History
   with "kept from <computer>, add-ons no longer available"), then apply
   the group's save. They must never be relinked to the new add-ons or
   override the save (R-07, R-08, A-14). Test the exact sequence from the
   check evidence.
5. **G2: retention bound.** Prune by count right after any publish and
   after retention is lowered. The in-flight protection from F9 applies
   only to an archive that a **newer** description references (for example
   a restore). It does not keep a snapshot just because it is recent. Every
   snapshot kept beyond the retention count shows why in History. Test that
   default retention holds at most 3 + 5 archives (plus link and conflict
   exceptions) after many saves.
6. **G3:** every message that names an action names one that is on screen
   in that state. Add a test that checks each problem message's named action
   against the actions offered.
7. **G6: readable history.** History rows and Log lines identify a snapshot
   the same way: kind, computer and local time (for example "settings from
   LENOVOFISH, 2 Dec 03:41"), with the short id in grey if kept at all.
   Settings rows show the add-ons snapshot they link to in the same form.

## Should fix

8. **Space check:** before Save add-ons, check free space where the
   temporary archive is written and refuse with a clear message if it is
   below the estimated archive size plus a margin. Before an apply, check
   space for staging. (The verifier filled the shared disk.)
9. **Quiet check timing** for measurement: log the duration of a quiet
   check only with `--dev`, never in normal runs, so A-50 still holds.

## Finish

Follow COMMON.md. Evidence at `docs/runs/run-013/evidence/R13-fix4.md`, with
a status line per item and every GUI text added or changed.
