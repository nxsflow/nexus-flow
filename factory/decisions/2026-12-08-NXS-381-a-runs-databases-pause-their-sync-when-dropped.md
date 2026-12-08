# 2026-12-08 · NXS-381 · A run's databases pause their sync when they are dropped

- Decided by: pm
- Why: NoCentralDB's sync thread holds a dropped database for 2 to 15 ms and may still write what the run's relay sent it. Its write transactions are deferred, so a write on the device's database opened again right after a run fails at once with "database is locked". A paused database records nothing more, so the run pauses both of its databases as each is dropped. A stop-gap, removed with NXS-390 once NoCentralDB closes a database before `drop` returns (NOC-889).
- Instead of: a bounded retry in the store's open path, which the failing write is not in; a retry of every write, which would make `Opened::write`'s closure `FnMut` for every caller; a sleep or retry in the test.
- Topics: migration, sync, testing
