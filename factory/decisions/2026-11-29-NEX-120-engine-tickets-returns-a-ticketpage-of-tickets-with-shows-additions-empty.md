# 2026-11-29 · NEX-120 · Engine::tickets returns a TicketPage of tickets with show's additions empty

- Decided by: coder on NEX-120
- Why: RFC 0002's seam has `Engine::tickets` take a `TicketQuery` "with a page and its cursor" and names `Ticket` as the type a ticket is read as, but no type for the page. `Engine::tickets` returns a `TicketPage` (`items`, `total`, `next_token`, `restarted`), each item a `Ticket` with the fields of a ticket in `list` and its derived state, and the fields `show` adds (texts, edges, notes, work, references) empty, so a list costs no read of notes, children or dependents. `TicketQuery`'s fields are the flags of `list` but `--focus` and `--goal`, which come with focus (NEX-152); `--in` is the field `within`. The `next` order of `--sort rank` leaves the goal in focus out while focus is not computed, as the RFC leaves it out for a reader whose `focus` is `null`, and puts a ticket without a due date after every one with one.
- Instead of: `show`'s full ticket for each item, which walks every ticket of the space once per listed ticket for `dependents`; a list type of its own, which the RFC does not name.
- Topics: tickets, seam, v2
