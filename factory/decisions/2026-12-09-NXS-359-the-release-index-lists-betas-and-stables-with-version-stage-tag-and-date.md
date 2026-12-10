# 2026-12-09 · NXS-359 · The release index lists betas and stables with version, stage, tag and date

- Decided by: coder on NXS-359
- Why: `release-notes/index.json` keeps the shape `cargo xtask next-version` already reads (NXS-356), `{"releases": [{"version", "stage", "tag", "date"}]}`, with `stage` `beta` for `X.Y.Z-beta.N` and `release` for `X.Y.Z`, and `tag` `v` plus the version. The reader refuses an entry whose stage does not match its version, an alpha, or a missing field, and a test checks that every committed entry has its `release-notes/X.Y.Z.md`. The file starts empty: nothing of v2 is published yet, so `next-version` answers as before.
- Instead of: a notes path or a list of betas per version in each entry, which the file name `X.Y.Z.md` already gives.
- Topics: release, release-notes
