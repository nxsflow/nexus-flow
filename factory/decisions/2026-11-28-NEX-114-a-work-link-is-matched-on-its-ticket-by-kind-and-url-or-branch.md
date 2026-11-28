# 2026-11-28 · NEX-114 · A work link is matched on its ticket by kind and URL, or by branch name for a branch alone

- Decided by: coder on NEX-114
- Why: RFC 0002 says `nxs ticket work` "updates the one with the same URL or branch" without saying among which links. `work` looks only at the ticket's own links (`byTicket`), so one PR that carries two tickets is a link on each, as NOC's slices were. A PR or an artifact is matched by its kind and URL; `--branch` beside `--pr` is the PR's branch, written to it, not a key; a branch linked alone is matched by its name among the ticket's branch links. A second call writes only the fields it gives and keeps the others, `createdAt` and `createdBy` included.
- Instead of: matching by URL across the space (`byUrl`), which would move a PR from one ticket to another; or matching a branch against a PR's branch too, which would turn a PR into a branch link or the other way round.
- Topics: tickets, work-links, v2
