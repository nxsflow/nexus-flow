# 2026-11-28 · NEX-113 · A reopen's note is its reason as written, and the closing comment stays

- Decided by: coder on NEX-113
- Why: RFC 0002 says `reopen` "adds the reason as a note" and clears `resolution`, `replacedBy` and `closedAt`. The note's body is the reason as the writer gave it, with no prefix, written in the same change as the ticket, with `createdAt` the instant of the ticket's `updatedAt` to the microsecond (NEX-115), as the reopen on a PR closed without merge writes its note (NEX-114); both reopens take the ticket's values from one function, so they cannot drift. `closingComment` is not cleared, as the RFC does not name it and NEX-114 kept it: the last close's reason stays readable until the next close replaces it. `reopen --reason` takes the text alone, as the RFC lists it; only `close --reason` reads `-` from stdin.
- Instead of: a body such as `Reopened: <reason>`, which the note's place on a reopened ticket already says; or clearing the closing comment, which would lose the reason of the close the reopen undoes.
- Topics: tickets, notes, nxs, v2
