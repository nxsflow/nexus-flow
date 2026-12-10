# 2026-11-29 · NEX-112 · A note is its own change and adds to the ticket only its mentions

- Decided by: coder on NEX-112
- Why: RFC 0002 adds the tickets a note cites to its ticket's `mentions` "in the same change", while NEX-115 had a note leave its ticket as it was, so that a note does not count as a field change in `byUpdatedAt`. Both hold when the note's change writes the note and adds its cited tickets to the ticket's `mentions` alone: the ticket's `updatedAt` and `updatedBy` stay as they were, and a note's own `createdAt` says when it was written. A note that cites nothing writes the note alone, as before. A note is append-only because no command or seam symbol changes one; the store's write path does not refuse a set on `ticketsNote`, since the RFC keeps deleting a note open for redaction.
- Instead of: setting the ticket's `updatedAt` and `updatedBy` in the note's change, which would make a note on a ticket a write of its fields; or writing the mentions in a second change, which the RFC's "same change" rules out.
- Topics: tickets, store, append-only, mentions, v2
- Supersedes: 2026-11-28-NEX-115-a-note-is-its-own-change-and-leaves-the-ticket-as-it-was.md
