---
type: fix
tickets: [NXS-438]
introduced: cycle
---
An `nxs` command no longer fails with "database is locked" while another `nxs` process of the same
device writes, or right after a migration run closes its databases.

## Symptom
A command that writes, such as `nxs request create` or `nxs ticket create`, failed with "the local
view failed: SQLite failed: database is locked".

## When
Another `nxs` process had the device's database open and wrote to it, such as `nxs request watch`
syncing, or `nxs migrate` wrote to the device's database right after a run that synced was closed.

## Cause
NoCentralDB began its write transactions without the write lock, so SQLite refused one at once when
another connection had committed after it read, and a dropped database was closed only after the
drop returned.

## Fix
nexus-flow now builds with NoCentralDB 0.5.0-beta.1, which takes the write lock before a write reads
and waits up to five seconds for another process's write, and closes a dropped database before the
drop returns.
