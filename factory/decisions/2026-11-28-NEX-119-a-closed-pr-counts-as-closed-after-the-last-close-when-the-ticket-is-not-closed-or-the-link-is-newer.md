# 2026-11-28 · NEX-119 · A closed PR counts as closed after the last close when the ticket is not closed or the link is newer

- Decided by: coder on NEX-119
- Why: RFC 0002 flags `pr_closed_unmerged` when a PR linked to the ticket was closed without merge after its last close. A work link records its state but no time for it, only its `createdAt`. So a PR link in state `closed` sets the flag when the ticket is not `closed`, has no `closedAt`, or was closed before the link was created. A close after the link clears it. The one case this cannot see: a PR linked before the close and recorded `closed` later, while other work keeps the ticket closed; it reads unflagged until the work link keeps the time of its state (reported to pm).
- Instead of: flagging every ticket with a closed PR, which flags a ticket closed again after its PR was replaced by other work, forever.
- Topics: tickets, derived-state, work-links, v2
