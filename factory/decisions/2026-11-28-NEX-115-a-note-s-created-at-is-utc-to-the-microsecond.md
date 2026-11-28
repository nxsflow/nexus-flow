# 2026-11-28 · NEX-115 · A note's createdAt is UTC to the microsecond

- Decided by: coder on NEX-115
- Why: RFC 0002 lists a ticket's notes oldest first through `byTicket` (`ticket`, `createdAt`), and its order is the text order of `createdAt`. A pm that restates right after an answer writes two notes in one second, which a time to the second would tie, and the tie would fall to the object id, a random order. So `nxs` writes a note's `createdAt` as `2026-11-28T09:00:00.000250Z`, always six digits, which sorts as text in the order the notes were written by one writer. Every note is written so, the note with which a closed PR reopens its ticket (NEX-114) included, whose `createdAt` is the instant of the ticket's `updatedAt` to the microsecond; a ticket's `createdAt` and `updatedAt` stay to the second (NEX-110), and a mix of the two forms would sort a note to the second after the notes of its own second.
- Instead of: a time to the second, which lists the notes of one second in no fixed order; or a sequence number of its own, a field the RFC does not declare.
- Topics: tickets, store, v2
