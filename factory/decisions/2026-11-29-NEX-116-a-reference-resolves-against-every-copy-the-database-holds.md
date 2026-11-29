# 2026-11-29 · NEX-116 · A reference resolves against every copy the database holds

- Decided by: coder on NEX-116
- Why: NoCentralDB RFC 0005 resolves a reference against the member's copies, but the beta SDK exposes no resolution call. So the store reads the target itself. When the database holds no copy of the target's space, or holds one of another model, the reference is `not_accessible`. When the copy holds the target, not deleted, as a `ticketsTicket` or a `goalsGoal`, it is `ok`. Otherwise it is `missing`. "Holds" means the database holds a copy, whether or not `nexus-flow.toml` opens the space, so a member that left a space but keeps its copy still reads `ok`, as NoCentralDB defines it. `show` lists the references in the order they were written, then by kind, space and object id. `--remove` deletes every live reference of the ticket with that kind and target, so concurrent duplicates go too, and refuses with `not_found` when there is none.
- Instead of: opening only the spaces `nexus-flow.toml` names, which would make every other repository's ticket `not_accessible`.
- Topics: tickets, references, nocentraldb, v2
