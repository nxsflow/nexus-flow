# 2026-12-02 · NXS-183 · The move folds with v1's flow and memory reducers, and still reads v1's data by its format

- Decided by: coder on NXS-183; the owner approves it with the PR, since it changes Cargo.lock
- Why: RFC 0008 has the move fold the ops "with v1's own reducers (`crates/core`, `crates/memory`)", and NEX-208 keeps both crates on `v2` because `nxs migrate` needs them. NXS-181 linked `nexus-flow-core` for the flow ops; the memory replay folds each memory op into an in-memory v1 memory store (`MemoryStore::open_in_memory` and `apply`), so `nexus-flow-migrate` also links `nexus-memory`. That adds one dependency edge to Cargo.lock and no new crate, in the PR's first commit (NXS-105). The reader still reads `.nxs/` by its format and never opens it through v1's code. `tests/skeleton.rs` allows `nexus-flow-core` and `nexus-memory` as the v1 crates the crate itself links, and `nxs-foundation` stays a dev-dependency.
- Instead of: restating v1's keep-if-beats registers for memories in the migrate crate, which tests a copy of v1's fold rather than v1's fold, against the RFC.
- Topics: migration, dependencies, crates
- Supersedes: 2026-12-01-NXS-181-the-move-folds-with-v1-s-flow-reducer-and-still-reads-v1-s-data-by-its-format.md
