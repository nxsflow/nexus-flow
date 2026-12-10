# 2026-12-10 · NXS-149 · goal list reads byStatus per status, and orders the goals out of focus by statusAt

- Decided by: coder on NXS-149
- Why: RFC 0005 lists the goals in focus in their order, then `proposed` and `later`, with `--all` adding `reached` and `dropped`, and says `byStatus` gives the others "longest-standing first". So `list` orders by status in that sequence, the goals in focus by their place, the others by `statusAt`, then key, then object id. NoCentralDB queries `byStatus` only with `status` fixed, so the goals are read once per status, as the coordination keys read them (NXS-144); a goal without a status, which only another client writes, is not listed, though `show` reads it as `later`. `--status` lists the statuses it names, in that same order whatever the order of the flags, and `--all` with `--status` adds `reached` and `dropped` to them. A key two goals hold is listed with `~` and the first digits of the object id, told apart among every goal of the space, as ticket keys are.
- Instead of: refusing `--all` with `--status`; or a new index on `goalsGoal` that fixes nothing, a model change for a goal no `nxs` writes.
- Topics: goals, cli, store, v2
