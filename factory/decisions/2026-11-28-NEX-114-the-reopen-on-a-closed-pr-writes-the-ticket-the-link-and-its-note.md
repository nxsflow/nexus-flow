# 2026-11-28 · NEX-114 · The reopen on a closed PR writes the link, the ticket and its note in one change

- Decided by: coder on NEX-114
- Why: RFC 0002 says the reopen happens "in the same change, with a note that names the PR". `work` writes the link, the ticket and a `ticketsNote` in one write of the repository space. The ticket is set as `nxs ticket reopen` will set it (`status` open; `resolution`, `replacedBy` and `closedAt` cleared; `closingComment` kept, as the RFC clears only those three), with `updatedAt` and `updatedBy` the writer's; the note's body is `Reopened: the PR <url> was closed without merge, and no other work holds the ticket.` Linking work without a reopen leaves the ticket's own record, `updatedAt` included, untouched, since the link is an object of its own. `show` keeps `notes` empty until NEX-115 reads them.
- Instead of: two changes, a link and then a reopen, which a sync could deliver apart; or touching the ticket's `updatedAt` on every link, which would make a recorded merge look like an edit of the ticket.
- Topics: tickets, work-links, notes, v2
