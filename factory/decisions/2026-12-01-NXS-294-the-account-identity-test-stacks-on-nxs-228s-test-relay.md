# 2026-12-01 · NXS-294 · The account-identity acceptance test stacks on NXS-228's test relay

- Decided by: coder on NXS-294
- Why: the acceptance test needs a relay that admits only the printed identity, and NXS-228 (PR #314) already brings NoCentralDB's in-process `TestRelay` behind the store's `testing::relay`; NXS-294 adds only `Relay::allowing_identity` to it, so the branch stacks on #314 and merges after it.
- Instead of: adding `ncdb-relay-server` to the workspace a second time in this PR, which would conflict with #314 in `Cargo.toml` and `Cargo.lock`.
- Topics: relay, testing
