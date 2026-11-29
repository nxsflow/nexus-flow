# 2026-11-28 · NEX-119 · holder_gone reads the repository space's current members

- Decided by: coder on NEX-119
- Why: an in-progress ticket carries `holder_gone` when its assignee is `member:<id>` and `<id>` is not among the repository space's current members, as `nxs member list` reads them, whether it was removed or never was one. A person (`account:`) or v1's free text is never gone, since `nxs` cannot tell. The cycle walk follows `dependsOn` from the ticket's dependencies and flags it when it comes back to it; a dependency that is not in the local copy ends the walk there.
- Instead of: reading the removed members' `spaceMember` records, which a member that was never added has none of.
- Topics: tickets, derived-state, members, v2
