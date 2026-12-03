# 2026-12-02 · NXS-301 · The run's relay is NoCentralDB's in-process relay, a normal dependency of the store

- Decided by: coder on NXS-301; the owner approves it with the PR, since it changes Cargo.toml
- Why: RFC 0008 has each run start a relay on loopback with `ncdb-relay-server`, its store in memory, admitting only the developer's account, stopping with the run and keeping nothing. `ncdb_relay_server::local::TestRelay` is exactly that (SQLite in memory, a free loopback port, `allow_identity`, stops when dropped, on a runtime of its own), though NoCentralDB documents it for tests. So `ncdb-relay-server` becomes a normal dependency of `nexus-flow-store`, and `store::migration::run` starts one per run; Cargo.lock does not change. The store's tests and `testing::relay` keep syncing through the same relay, and `test-support` no longer enables a dependency. Only the store names the relay, so the SDK boundary (NEX-89) holds.
- Instead of: running the crate's `Server` on `ncdb-relay`'s store ourselves, which adds `ncdb-relay` and a Tokio runtime to the store for what `TestRelay` already does; or keeping the relay a test-only dependency, which leaves the move without its relay.
- Topics: migration, relay, dependencies, nocentraldb
- Supersedes: 2026-11-30-NXS-228-tests-sync-through-nocentraldb-s-in-process-test-relay-which-only-the-store-names.md
