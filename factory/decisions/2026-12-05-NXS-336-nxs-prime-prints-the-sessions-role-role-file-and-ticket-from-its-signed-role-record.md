# 2026-12-05 · NXS-336, NXS-326 · nxs prime prints the session's role, role file and ticket from its signed role record

- Decided by: Carsten
- Why: the owner answered NXS-326, question 1, with "Ja" (comment of 2026-12-05 12:18:40 UTC): a session that runs `nxs prime` at its start and after a compaction gets who it is back from the same command that gives it the rules. The role comes only from the member's signed role record (RFC 0001, "The role record"), never from anything the session can edit. The record holds the ticket as an `nc.ref`, so `ticket` prints that ref as `nxs member list` does and `ticket_key` the key when the local copy holds the ticket, else `null` (the owner's answer on NXS-336, 2026-12-05). A member without a record gets no role block, and the JSON keys sit beside an unchanged `decisions`; `--md` and the terminal view show the role block first. RFC 0003, "`nxs prime`", carries the design.
- Instead of: reading the role or ticket from an environment variable the session can edit; `ticket` as the key alone, `null` before a sync; refusing when the record's ticket is not in the local copy.
- Topics: prime, decisions, roles, output, v2
