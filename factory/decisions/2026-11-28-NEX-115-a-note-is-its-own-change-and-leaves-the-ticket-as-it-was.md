# 2026-11-28 · NEX-115 · A note is its own change and leaves the ticket as it was

- Decided by: coder on NEX-115
- Why: RFC 0002 makes a note an object of its own, with its own author and time, and gives a ticket's `updatedAt` and `updatedBy` as the last write of the ticket. `nxs ticket note` writes the note alone, in one change, and does not touch the ticket, so a note does not count as a field change in `byUpdatedAt`; a note's own `createdAt` says when it was written. A note is append-only because no command or seam symbol changes one; the store's write path does not refuse a set on `ticketsNote`, since the RFC keeps deleting a note open for redaction.
- Instead of: setting the ticket's `updatedAt` and `updatedBy` in the note's change, which would make a note on a ticket a write of the ticket; or declaring `ticketsNote` write-once, which would refuse the delete the RFC keeps for redaction.
- Topics: tickets, store, append-only, v2
