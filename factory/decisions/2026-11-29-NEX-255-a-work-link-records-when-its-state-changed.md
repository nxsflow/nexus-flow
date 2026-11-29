# 2026-11-29 · NEX-255 · A work link records when its state changed

- Decided by: Carsten
- Why: RFC 0002 flags a ticket `pr_closed_unmerged` when a linked PR was closed without merging after the ticket was closed, but a work link stored only `createdAt`, so a PR linked before the close and recorded closed later went unflagged. `ticketsWork` gains an optional `stateAt`, the instant `state` was last set, written by `nxs ticket work` whenever it sets the state; the flag compares it with the ticket's `closedAt`, and a link written before the field keeps today's reading by `createdAt`. RFC 0002, "Work links" and "Derived state", says so.
- Instead of: (b) keeping only `createdAt` and accepting the missed case.
- Topics: tickets, work-links, model, v2
