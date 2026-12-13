# 2026-12-13 · NXS-473 · The NXS-320 pin test provokes its race up to 200 rounds

- Decided by: pm; recorded by coder on NXS-473
- Why: `sync_stale_count` pins a race inside NoCentralDB's `Db::open` that nexus-flow cannot hold open, so it provokes it round after round and stops at the first stall. On NoCentralDB 0.5.0-beta.2 a round stalls with probability about 0.15 (release, Linux, 20 runs), so 20 rounds missed in about 4% of runs and turned quality-gates red on PR #490. 200 rounds miss with probability about 8e-15, and a run that stalls takes no longer. Raising the rounds that provoke the race is not a retry of a flaky assertion. A hook in `Db::open` from NoCentralDB, which pm asks for, would make the test deterministic.
- Instead of: 20 rounds; dropping the pin test and relying on the sync wait's reopen alone.
- Topics: tests, sync, nocentraldb
