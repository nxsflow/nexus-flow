# 2026-11-30 · NXS-239 · A decision's subject whose key two tickets hold stays label only

- Decided by: pm, on NXS-239
- Why: two members can share a tag (RFC 0002, "Two members with one tag"), so two tickets of the space can hold one key. RFC 0003, "decisionsSubject", does not say which of them a subject names. A decision is write-once, so a wrong link could never be corrected. The subject keeps its label, which `--ticket` finds through `byLabel`, as a mention of such a key links neither ticket (RFC 0002, "Mentions").
- Instead of: linking one of the tickets, such as the oldest, which would write a guess into an append-only record; or refusing the decision, which would block a writer over a clash it did not make.
- Topics: decisions, tickets, keys, v2
