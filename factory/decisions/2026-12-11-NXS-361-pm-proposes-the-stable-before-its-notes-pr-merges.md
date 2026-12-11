# 2026-12-11 · NXS-361 · pm proposes the stable before its notes PR merges, and the owner merges it and tags in one step

- Decided by: coder on NXS-361
- Why: The owner confirms the stable notes and sets the stable tag (NXS-350), so the runbook puts both in one owner step. pm runs `cargo xtask promotion-check X.Y.Z` on `origin/release/X.Y` before the notes PR merges and proposes the stable with that table, the notes artifact and the notes PR. The table stays true after the merge: the notes PR changes only `release-notes/` and `changes/`, which the same-product-code condition allows, and `verify-tag` holds the tag itself to V5 to V8 when the owner pushes it.
- Instead of: merging the stable notes PR first and running the check on the merged head, which takes the owner twice, once for the merge and once for the tag.
- Topics: release, factory
