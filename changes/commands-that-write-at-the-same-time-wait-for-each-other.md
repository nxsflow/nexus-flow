---
type: feature
tickets: [NXS-668]
facade: breaking
---
nxs commands that write the same database at the same time now wait for each other.

## Problem
Two nxs commands of one device or session that wrote at the same time, such as parallel agents in one session or a command beside `nxs sync --watch`, ran side by side on the same database.

## Use
Nothing to run. A command that writes takes its database's lock, `<database>.lock` beside it, when it opens the database, and lets go when it closes it; it does not hold it while it waits for you or for the network, such as for a browser during `nxs sync`'s set-up or for the relay in `nxs session end`. `nxs member requests` keeps it until you answer its question, so other commands of the device that write wait meanwhile. A command that finds the lock held prints `nxs: waiting for another nxs command that writes <database> (at most 60s)` on stderr once, never on stdout, so `--json` output stays as it was, and after 60 seconds fails with code `database_busy`. Commands that only read take no lock and cannot write. `nxs sync`, with `--watch` or without, lets go of the lock while it waits: it writes its own records, the factory space, GENESIS and the origin on a second handle under the lock, on its first sync and then at most once a minute. The lock is freed when a process ends, however it ends.

On the seam the lock is off unless a process turns it on: an embedder that writes a database beside `nxs` calls `write_lock::enable(wait, waiting)` once at start. `InitError` has the new variant `Busy`, which an exhaustive `match` must now handle; `write_lock` also marks a process that only reads (`reading`) and holds the lock around a write (`hold`); `Engine::stop_writing` lets an engine that stays open go of it.
