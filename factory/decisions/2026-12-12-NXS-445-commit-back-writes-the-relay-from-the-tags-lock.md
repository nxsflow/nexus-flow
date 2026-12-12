# 2026-12-12 · NXS-445 · commit-back writes each release's relay into its index entry, from Cargo.lock at the tag

- Decided by: coder on NXS-445
- Why: the agreed place, "a `relay` field on each version's entry in `release-notes.json`", is `release-notes/index.json` today: the root `release-notes.json` and `changelog::consume` are gone (NXS-357, NXS-436), and `cargo xtask version set` writes only the manifests. `cargo xtask commit-back` is the one step that writes an index entry, and it reads `Cargo.lock` at the tag, so the value is the ncdb-relay the release was built and tested with even when `main`'s pin has moved on. The landing site's changelog (`content.json`) lists the five newest entries without it; the field stays out of the content contract.
- Instead of: deriving the value in `cargo xtask version set` from the working tree, which writes no index entry and would read `main`'s lock rather than the tag's; or a release asset, which the agreement rules out.
- Topics: release, relay, release-notes
