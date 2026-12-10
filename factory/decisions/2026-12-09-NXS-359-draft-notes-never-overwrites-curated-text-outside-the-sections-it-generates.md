# 2026-12-09 · NXS-359 · draft-notes never overwrites curated text outside the sections it generates

- Decided by: coder on NXS-359
- Why: The file of a version is curated from its first beta on. `cargo xtask draft-notes X.Y.Z` writes the whole skeleton only when the file does not exist, and refuses for the first beta when it does. For beta `N` above 1 (one above the highest `vX.Y.Z-beta.N` tag, as `next-version --beta` counts) it replaces only *Changes since beta*, with the non-internal fragments added since `vX.Y.Z-beta.(N-1)`. `--stable` replaces only *Fixed bugs*, whose rule differs on the stable ring, and drops *Changes since beta*. Fragments, index and tags are read at `--head`, as `next-version` reads them; the file is written to the working tree.
- Instead of: redrafting the whole file at every beta, which loses the curation, or a separate command per stage.
- Topics: release, release-notes
