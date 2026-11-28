# 2026-11-28 · NEX-115 · A reply to another ticket's note is validation, to no note not_found

- Decided by: coder on NEX-115
- Why: RFC 0002 gives `--reply-to <note id>` and the ticket asks that a note of another ticket be refused. A reply names a note by its object id, so `nxs` refuses with v1's `validation` when that note is on another ticket, and with v1's `not_found` when the space holds no note with that id, a text that is no object id or a ticket's id included, as `nxs decision add` refuses a decision to supersede that is not there. Both write nothing. No new error code is needed.
- Instead of: `key_not_found` for an unknown note, which RFC 0002 gives a ticket's key; or accepting a reply across tickets, which would thread a conversation over two tickets.
- Topics: tickets, nxs, v2
