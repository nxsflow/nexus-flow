# 2026-11-30 · NXS-239 · A decision's subject links the one ticket of the space that holds its key

- Decided by: coder on NXS-239
- Why: RFC 0003, "decisionsSubject", writes `ticket` when the subject resolves, without saying when a label resolves. Ticket keys are RFC 0002 keys, so `nxs decision add --ticket` accepts keys and key ranges, as RFC 0003, "Writing a decision", already says (NEX-207). A label resolves when it is a key and exactly one live ticket of the repository space holds it through `ticketsTicket.byKey`, the rule a mention links by (RFC 0002, "Mentions"). A key no ticket holds, a key two tickets hold, and an old ticket id such as `NEX-22` stay label only, which `--ticket` still finds through `byLabel`. A decision is write-once, so a subject that does not resolve when the decision is written stays label only.
- Instead of: linking one of two tickets that share a key, which would guess; or resolving at read time instead of writing `ticket`, which leaves `byTicket`, the index a ticket's view lists its decisions through, empty.
- Topics: decisions, tickets, keys, v2
- Supersedes: 2026-11-27-NEX-127-a-decisions-subjects-are-written-with-their-labels-alone-for-now.md
