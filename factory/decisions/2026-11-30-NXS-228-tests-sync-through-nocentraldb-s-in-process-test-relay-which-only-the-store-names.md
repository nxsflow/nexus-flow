# 2026-11-30 · NXS-228 · Tests sync through NoCentralDB's in-process test relay, which only the store names

- Decided by: coder on NXS-228
- Why: `ncdb-relay-server` publishes `local::TestRelay` from the SDK's own tag (NOC-507), so it is pinned in `[workspace.dependencies]` at `=0.2.0-beta.2` beside the SDK and moves with it. The store has it as a dev-dependency for its own tests, and as an optional dependency behind `test-support` for `testing::relay::Relay`, which the crates above reach through the seam's `testing` re-export: the SDK boundary (NEX-89) holds, and no build that ships links a relay. A session member has no relay setting yet (NXS-230), so the test of a role session reading the space opens the session's database on the SDK with the relay added and reads through the store off the network.
- Instead of: a TCP listener that never answers, which cannot show a write reaching another member; a relay process started from a binary, which no crate publishes; or a test relay in each crate's own dev-dependencies, which breaks the SDK boundary.
- Topics: sync, relay, testing, nocentraldb
