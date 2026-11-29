# 2026-11-29 · NEX-121 · closed and recap read every ticket through byUpdatedAt until NEX-233

- Decided by: coder on NEX-121
- Why: RFC 0002, "Indexes", reads the `closed` lane through `byClosedAt`, whose equality prefix holds `archivedAt` unset, which the Rust SDK at 0.1.0-beta.1 refuses (NEX-233), as for `byStatus` in `list` (decision of NEX-120). Every lane reads the tickets as `list` does, through `byUpdatedAt`, and takes its tickets and its order in memory: `closed` the closed and unarchived ones by `closedAt`, newest first, `recap` the closed ones, archived included, the same way. `next`'s tiers need every ticket's parent and status in any case. The answers do not change when the lanes move to `byClosedAt`, `byClosedAtAll` and `byStatus` once the SDK selects an unset field, only the cost of a read.
- Instead of: `byClosedAtAll` for `recap` alone, which would read the tickets twice for no change in the answer.
- Topics: tickets, indexes, nocentraldb, v2
