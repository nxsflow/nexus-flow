# 2026-11-28 · NEX-114 · A new PR is recorded open, and only recording --state closed reopens a ticket

- Decided by: coder on NEX-114
- Why: RFC 0002 lets `--state` be left out. A coder records the PR when it opens it, so a new PR link without `--state` is `open`, and an update without it keeps the recorded state. The reopen is the RFC's "recording a PR as closed": only a write that gives `--state closed` reopens, so adding a branch or a commit to a PR recorded closed earlier leaves a done ticket done. A PR with no recorded state, which only the move from v1 could write, is no open or merged PR and does not hold a done ticket.
- Instead of: leaving a new PR's state unset, which makes "open or merged" unanswerable for it; or reopening whenever the link ends up closed, which reopens a ticket on a write that recorded nothing new about the PR.
- Topics: tickets, work-links, v2
