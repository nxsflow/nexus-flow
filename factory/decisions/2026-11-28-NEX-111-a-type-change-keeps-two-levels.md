# 2026-11-28 · NEX-111 · A type or parent change keeps two levels, and an epic with children keeps its type

- Decided by: coder on NEX-111
- Why: RFC 0002 allows two levels: only an epic may be a parent, and every other type has at most one epic parent. `update` checks the ticket as it will be: a new parent must be an epic and not the ticket itself (`validation`, naming the key), an epic may have no parent, whether the type or the parent changes, and an epic that has children cannot take another type until they are moved, which would leave them under a ticket that is no epic. `--set type=epic --set parent=` in one call turns a child into an epic.
- Instead of: checking the type and the parent each against the stored ticket alone, which refuses a change that is valid as a whole.
- Topics: tickets, v2
