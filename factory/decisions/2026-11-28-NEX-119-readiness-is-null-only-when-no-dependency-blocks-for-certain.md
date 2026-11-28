# 2026-11-28 · NEX-119 · Readiness is null only when no dependency blocks for certain

- Decided by: coder on NEX-119
- Why: RFC 0002 makes the readiness behind a done dependency `null` for a caller without a checkout. `ready`, `blocked` and `deferred` combine as three-valued logic, so a ticket that an open dependency or a cycle blocks reads `blocked: true` for every reader, whatever the done dependency beside it is, and a ticket with no `deferUntil` after now reads `deferred: false` even while `blocked` is `null`. A ticket that is not open, or is archived, is `false` for all three. A deleted dependency resolves; the local copy still reads it, so `show` lists it in `deps` as before and counts it resolved.
- Instead of: `null` for all three as soon as any dependency is not known, which hides a block every reader can see.
- Topics: tickets, derived-state, v2
