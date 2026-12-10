# 2026-12-01 · NXS-181 · The replay's property test generates its logs with a seeded generator of its own

- Decided by: coder on NXS-181
- Why: the acceptance asks for a property test on generated logs, and the workspace has no property-testing crate. A small xorshift generator in the test drives three v1 stores through creates, field writes, edge and label adds and removes, deletions and merges for a fixed set of seeds, so a failure names its seed and runs again the same way.
- Instead of: adding `proptest` or `quickcheck`, which adds crates to Cargo.lock for one test.
- Topics: migration, testing, dependencies
