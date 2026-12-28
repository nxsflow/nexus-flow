# 2026-12-28 · NXS-637 · The proposals of a space are listed by status and whole, by two more indexes

- Decided by: coder on NXS-637, agreed by pm
- Why: RFC 0013 gives `factoryProposal` the one index `byKey`, with `key` as its equality prefix, so a query finds a proposal only by its key. `nxs factory proposals [--status]` and the open proposal that `nxs factory list` names for each part could not list proposals without knowing their keys first. The model adds `factoryProposal.byStatus` (`status`, `createdAt`; equality on `status`) and `factoryProposal.byCreatedAt` (`createdAt`), both in the space, an additive change from model version 21 to 22. `byKey` still finds a proposal as the RFC says; the new indexes only list. pm carries the amendment of RFC 0013 to the owner, beside NXS-635's.
- Instead of: one index by status alone, which lists every proposal only with a query per status; scanning the space's changes, which NoCentralDB offers no query for.
- Topics: model, factory
