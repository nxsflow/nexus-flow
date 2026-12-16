# 2026-12-16 · NXS-526 · tickets() gives design, acceptance criteria and closing comment in the same call

- Decided by: coder on NXS-526
- Why: they are plain fields of the stored ticket, so the list reads them at no cost from the walk it already makes for description, dependencies and notes. A page opening a ticket's details then needs no second call, and the package keeps one read path. A separate `ticket(spaceId, key)` would run `show`, which walks every ticket of the space again for each ticket opened. To give `tickets()` the fields of `show` without a `show` per ticket, which took about six times as long as the list on 500 tickets, the seam's `TicketQuery` gained `details`: the list fills those fields in the same walk and derives `dependents` from the other tickets' dependencies.
- Instead of: a separate `engine.ticket(spaceId, key)` for design, acceptance criteria and closing comment; or `tickets()` calling `Engine::ticket` for each listed ticket
- Topics: browser, tickets
