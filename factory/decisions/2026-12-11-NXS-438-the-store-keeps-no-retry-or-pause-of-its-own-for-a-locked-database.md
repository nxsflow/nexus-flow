# 2026-12-11 · NXS-438 · The store keeps no retry or pause of its own for a locked database

- Decided by: coder on NXS-438
- Why: NoCentralDB 0.5.0-beta.1 closes a dropped database before the drop returns (NOC-889, NOC-893) and begins every write transaction IMMEDIATE, so a write waits for another open's write in the SDK's 5 s busy timeout (NOC-892). The two stop-gaps that covered those gaps go: a run's databases no longer pause their sync when dropped, and the store's write path writes each change once, its closure `FnOnce` again. Two seam tests hold the line without them: a write beside another open that writes (`crates/store/tests/concurrent_write.rs`), and a write to the device right after a syncing run is dropped (`migration::run::tests`).
- Instead of: keeping the retry and the pause as a second guard, which would hide a regression in NoCentralDB instead of failing the seam tests.
- Topics: store, sync, migration
- Supersedes: 2026-12-08-NXS-381-a-runs-databases-pause-their-sync-when-dropped.md, 2026-12-09-NXS-406-a-write-locked-by-another-open-is-recorded-and-written-again.md
