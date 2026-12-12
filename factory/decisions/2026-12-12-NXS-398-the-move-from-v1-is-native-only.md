# 2026-12-12 · NXS-398 · The move from v1 is native only, and Error::Migrate with it

- Decided by: coder on NXS-398
- Why: `nexus-flow-migrate` links v1's crates, whose `getrandom` has no wasm backend, and the store's `migration::run` runs its own relay on loopback through `ncdb-relay-server`, which needs sockets. A browser has no v1 workspace to move, so both are native-only dependencies, and the seam's `migrate`, its re-exports and the `Error::Migrate` variant exist only off wasm32. The migration records and constants the write path reads stay on every target.
- Instead of: a wasm32 stub of the move that always refuses, which would keep `Error::Migrate` on every target but ship v1's crates to the browser.
- Topics: manufakt, migration, store
