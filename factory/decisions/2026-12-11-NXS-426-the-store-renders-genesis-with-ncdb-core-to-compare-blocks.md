# 2026-12-11 · NXS-426 · The store renders GENESIS with ncdb-core to compare its blocks

- Decided by: coder on NXS-426
- Why: the step from git into the space (RFC 0004) compares the file's blocks with the body's as NoCentralDB renders them, and the SDK renders only a field it holds. The store depends on `ncdb-core` at the SDK's pin (=0.4.0-beta.2) and uses its public `rich_text::anchor::from_markdown` and `rich_text::read::markdown` on a scratch state, with no database; it stays inside the store, the one crate that already depends on NoCentralDB, and moves with the SDK's pin (NOC-903 next). The merge works on whole top-level blocks, split with pulldown-cmark, and "behind" is decided by git ancestry, since two commits of one second carry no order.
- Instead of: writing each file into a scratch database to read its rendering back; comparing the file's own bytes with the rendering, which differ in spelling (`*` and `-`); ordering commits by committer date alone.
- Topics: genesis, nocentraldb, storage
