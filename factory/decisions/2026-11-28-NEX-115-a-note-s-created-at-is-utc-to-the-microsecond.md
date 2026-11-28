# 2026-11-28 · NEX-115 · A note's createdAt is UTC to the microsecond

- Decided by: coder on NEX-115
- Why: RFC 0002 lists a ticket's notes oldest first through `byTicket` (`ticket`, `createdAt`), and its order is the text order of `createdAt`. A pm that restates right after an answer writes two notes in one second, which a time to the second would tie, and the tie would fall to the object id, a random order. So `nxs` writes a note's `createdAt` as `2026-11-28T09:00:00.000250Z`, always six digits, which sorts as text in the order the notes were written by one writer; a ticket's `createdAt` and `updatedAt` stay to the second (NEX-110).
- Instead of: a time to the second, which lists the notes of one second in no fixed order; or a sequence number of its own, a field the RFC does not declare.
- Topics: tickets, store, v2
