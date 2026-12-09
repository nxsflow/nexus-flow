---
type: fix
tickets: [NXS-406]
introduced: cycle
---
A write such as `nxs request comment` no longer fails with "database is locked" while another `nxs` command, such as `nxs request watch`, has the same database open.

## Symptom
The command exited 1 with `{"error":{"kind":"io","msg":"the local view failed: SQLite failed: database is locked"}}`.

## When
Another `nxs` process of the same device had its database open and wrote at the same moment, as `nxs request watch` does whenever a sync brings changes in.

## Cause
The database's write transactions start as readers. When the other connection commits in between, SQLite refuses the write at once instead of waiting for the lock.

## Fix
The write is recorded and tried again, with a short pause, for up to five seconds; SQLite wrote nothing of the refused try.
