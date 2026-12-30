---
type: feature
tickets: [NXS-668]
facade: breaking
---
nxs commands that write the same database at the same time now wait for each other.

## Problem
Two nxs commands of one device or session that wrote at the same time, such as parallel agents in one session or a command beside `nxs sync --watch`, ran side by side on the same database.

## Use
Nothing to run: a command that writes takes its database's lock, `<database>.lock` beside it, before it opens the database and keeps it until it ends. A command that finds it held prints `nxs: waiting for another nxs command that writes <database> (at most 60s)` on stderr once, and after 60 seconds fails with code `database_busy`. Commands that only read take no lock, nor does `nxs sync`, with `--watch` or without, while it waits: it writes its own records, the factory space, GENESIS and the origin on a second handle under the lock, on its first sync and then at most once a minute. The lock is freed when a process ends, however it ends. On the seam, `InitError` has the new variant `Busy`, which an exhaustive `match` must now handle; `write_lock` turns the lock on (`enable`), marks a process that only reads (`reading`, `stop_writing`) and holds it around a write (`hold`); `Opened::fresh` opens a second handle under it; `Opened::reopen` is public.
