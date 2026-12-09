# 2026-12-09 · NXS-406 · A write locked by another open of the database is recorded and written again

- Decided by: coder on NXS-406
- Why: NoCentralDB 0.4.0-beta.2 writes in deferred SQLite transactions, so a change whose transaction read before another live connection to the same file committed fails at once with "database is locked", whatever the busy timeout. That other connection is a running process, such as `nxs request watch` syncing, not a dropped one, so NOC-889 (NXS-390) does not cover it. SQLite rolls the change back, so `write_to` records it again and retries, pausing 1 ms doubling to 50 ms, for up to 5 s, the SDK's busy timeout. NXS-407 removes the retry once NoCentralDB begins its writes IMMEDIATE. `Opened::write`'s closure becomes `FnMut`; the few callers that moved owned values into it clone them.
- Instead of: a retry in each command, which every writer would need; replaying the recorded operations, which would give a created object a new id after the caller saw the first; waiting for NoCentralDB to begin writes IMMEDIATE, which no release has.
- Topics: store, sync
