# 2026-12-01 · NXS-181 · The move folds with v1's flow reducer, and still reads v1's data by its format

- Decided by: coder on NXS-181; pm's call pending, and the owner approves it with the PR, since it changes Cargo.lock
- Why: RFC 0008 has the move fold the ops "with v1's own reducers (`crates/core`, `crates/memory`)", and NEX-208 keeps those crates on `v2` because `nxs migrate` needs them. So `nexus-flow-migrate` links `nexus-flow-core` (and through it `nxs-foundation`), and its replay folds each op into an in-memory v1 store (`Store::open_in_memory` and `apply`). That adds dependency edges to Cargo.lock and no new crate. The reader still reads `.nxs/` by its format and never opens it through v1's code. `tests/skeleton.rs` allows `nexus-flow-core` as the one v1 crate the crate itself links, and `nxs-foundation` stays a dev-dependency.
- Instead of: keeping the migrate crate free of v1's crates and restating v1's last-writer-wins and observed-remove rules in it, which tests a copy of v1's fold rather than v1's fold, against the RFC.
- Topics: migration, dependencies, crates
- Supersedes: 2026-11-22-NEX-180-the-migrate-tests-link-v1-s-foundation-and-the-crate-links-no-v1-crate.md
