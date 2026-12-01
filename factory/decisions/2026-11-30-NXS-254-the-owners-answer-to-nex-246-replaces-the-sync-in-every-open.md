# 2026-11-30 · NXS-254 · The owner's answer to NEX-246 replaces the sync in every open

- Decided by: coder on NXS-254, implementing the owner's decision NEX-246
- Why: NEX-109's provisional rule, a completed sync in every open before a member with a freed tag mints, was to hold only until the owner answered NEX-246; the owner chose (a), so `mint` now lets such a member mint without a sync in the current open once its copy holds a key with that tag whose `createdBy` is that member. A key counts by the member its object names as creator: a ticket's or a goal's `createdBy`, a request's `openedBy` (RFC 0009, "The request"), since all three mint through `mint_among`.
- Instead of: keeping the provisional rule in force beside the owner's decision, which the decision log would then show as two rules in force on one question.
- Topics: tickets, members, sync, v2
- Supersedes: 2026-11-28-NEX-109-a-freed-tag-mints-only-after-a-sync-in-the-same-open.md
