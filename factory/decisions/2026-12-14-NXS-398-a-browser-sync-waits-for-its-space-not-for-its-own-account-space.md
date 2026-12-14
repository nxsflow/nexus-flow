# 2026-12-14 · NXS-398 · A browser sync waits for its space to be caught up, not for its own changes to be confirmed

- Decided by: coder on NXS-398
- Why: the browser's database writes nothing into the space it reads, and its own account space is one a relay that admits only known accounts refuses (manufakt.io's relay, NoCentralDB's test relay), so a wait on every unconfirmed change, as `nxs sync` waits, would never end there.
- Instead of: `sync::wait`, which waits until nothing is behind or unconfirmed and records the time in the member's settings, which a database in memory has not.
- Topics: sync, browser
