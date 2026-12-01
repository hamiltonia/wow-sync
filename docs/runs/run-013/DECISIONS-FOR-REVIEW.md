# Run 013 decisions for owner review

Judgment calls made under D-36. Each lists the choice, the alternatives and
the reason.

## OD-1 (Q13-4): archive format is tar + zstd, level 3

- **Choice:** each snapshot is a `.tar.zst` archive (zstd level 3, streamed).
- **Evidence ([R13-spike](evidence/R13-spike.md)):** on the owner-size
  add-ons (35,852 files, 3.75 GB), tar+zstd L3 made 3.23 GB in 13.3 s and
  extracted in 35.4 s, at under 10 MiB peak memory. zip+zstd took 21.0 s and
  54.7 s (3.33 GB); zip deflate took 60.3 s and 58.0 s (3.30 GB), at about
  23 MiB. Settings are about 129 KB and take under 0.1 s in every format.
- **Alternatives:** zip deflate (opens in Explorer, but 4.5x slower to
  create) and zip+zstd (random access, but slower and not readable by
  Explorer either). zstd level 1 saves 5 s for 25 MB more; level 9 saves
  26 MB for 29 s more.
- **Conditions for the engine:** its own entry guard (tar silently skips `..`
  and creates real symlinks), hash check before extract, staging then swap
  (a truncated tar.zst writes partial output). A first Save on freshly
  copied files may be much slower if Defender scans them; it was observed
  once (659 s against 60 s) and not proven.
- **Storage:** about 9.7 GB per variant in Dropbox with the default 3
  add-ons snapshots. Lowering add-ons retention reduces it.
