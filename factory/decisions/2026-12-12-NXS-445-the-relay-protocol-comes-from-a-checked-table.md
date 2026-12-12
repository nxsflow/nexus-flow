# 2026-12-12 · NXS-445 · The relay's wire protocol comes from a checked table in xtask, one row per ncdb-relay version

- Decided by: coder on NXS-445
- Why: `ncdb_relay::wire::VERSIONS` exports the relay's protocol versions, but nocentraldb keeps the member's (`sync::wire::VERSIONS`) crate-private, and xtask cannot read any crate at a tag's version. `PROTOCOLS` in `xtask/src/relay.rs` says it per version, checked by hand in both crates (0.5.0-beta.1 and 0.5.0-beta.2 speak 1). A lock that pins a version without a row is refused at commit-back, and a test fails when the workspace pin moves to a version without one, so someone checks again. Rows stay for older lines' tags.
- Instead of: one constant for the current pin, which would refuse a backport's commit-back once `main` moves on; or a dev-dependency on ncdb-relay in xtask, which reads only the relay's side, at `main`'s version, and moves the pinned dependencies that wait for the owner.
- Topics: release, relay, dependencies
