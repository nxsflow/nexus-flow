# 2026-11-30 · NXS-275 · `nxs device join` and `nxs device pair` print the text the next command takes

- Decided by: Carsten (on NXS-275, 2026-11-30)
- Why: the three commands must chain, as `complete-pairing` does (NEX-265), and a waiting device does not know its own id before R16 (NEX-259), so `member_id` is `null` from `join` until then.
- Instead of: another shape or other state names.
- Topics: nocentraldb, members, cli
