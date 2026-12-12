# 2026-12-12 · NXS-427 · The import writes through a member of its own, tickets first and then edges, work and notes, and a second run writes only what is missing

- Decided by: coder on NXS-427
- Why: the import writes as RFC 0008's migration member does: a member with role `migration` and the owner's tag, over a relay on loopback in this process, removed once the device holds what it wrote. So every imported change is signed and told apart from the owner's own work, and the tag is free again afterwards. Each ticket is one change, in Linear number order, so every edge's target exists when the second pass adds the edges, work links and notes, one change each. There are no migration records, so a re-run does not look anything up by Linear's own ids:
  - It finds an earlier import's tickets through `byV1Id` and leaves them as they are.
  - It reports a field Linear changed since then as `diverged`, and the space keeps its own value.
  - It adds the missing edges (sets, add-wins), the work links whose URL or branch and commit the ticket lacks, and the notes whose time and body it lacks.
  The work links of a done ticket come from commit titles that name `NXS-n` or `NEX-n`, since the team's tickets moved from `NEX` with their numbers. The on-main rule reads only the key and `v1Id`, so a ticket only `NEX-n` names reads done and not on main, and the report lists it as `named_only_by_old_key`.
- Instead of: writing as the device's member, which the space could not tell from the owner's work; migration records per change, which would make `migrationRecord`'s `source` take a new value, a stored-format change; and one change per ticket with its edges, which would need its targets to exist first.
- Topics: tickets, migration, linear
