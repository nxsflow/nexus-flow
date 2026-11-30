# 2026-11-30 · NEX-273 · A work link's stateAt stays inside the store

- Decided by: coder on NEX-273
- Why: RFC 0002 adds `stateAt` to `ticketsWork` for the flag `pr_closed_unmerged`, but its JSON fixes `show`'s `work` as `{kind, url, branch, state, commit, on_main, created_at}`, and the seam's `WorkLink` is a public surface GENESIS.md reserves for the owner. So the store reads `stateAt` beside each work link and hands it only to the flag; neither the JSON nor `WorkLink` gains a field. `nxs ticket work` writes it whenever it writes `state`, also the `open` a new PR is recorded with, and leaves it as it was when it writes no state. The flag compares the link's `stateAt`, or its `createdAt` without one, with the ticket's `closedAt` in whole seconds, strictly after, as NEX-119 compared `createdAt`.
- Instead of: a `state_at` field on `WorkLink` and in the JSON, a change to two public surfaces the RFC does not name.
- Topics: tickets, work-links, derived-state, v2
