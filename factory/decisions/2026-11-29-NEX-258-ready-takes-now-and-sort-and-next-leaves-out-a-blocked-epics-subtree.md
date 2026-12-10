# 2026-11-29 · NEX-258 · `ready` takes `--now` and `--sort`, and `next` leaves out a blocked epic's subtree

- Decided by: Carsten
- Why: #262 builds v1's lanes, and RFC 0002 says "v1's lanes, with v1's flags". v1 has no `ready` verb, so it has no flags to keep; it takes `--now <time>` and `--sort rank|id`, as `next` and `list` do. v1's `next` leaves out the whole subtree of a blocked epic (rule 07a), which RFC 0002's `ready` did not say; `next` now does so, so it never offers work under an epic that cannot move. RFC 0002, "Commands, JSON and the seam" and "Derived state", says so.
- Instead of: `ready` without flags of its own; judging a blocked epic's children on their own in `next`.
- Topics: tickets, lanes, cli, v2
