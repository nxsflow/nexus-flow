# 2026-11-29 · NEX-256 · `list`, its page and the owner's queue follow v1's `nxf list`

- Decided by: Carsten
- Why: #259 brought three things RFC 0002 did not name: the JSON envelope of `nxs ticket list`, the type `Engine::tickets` returns, and what "open" means in the owner's queue. The owner chose v1's behaviour for all three ("Bitte übernehme das Verhalten hierzu aus `nxf`"): a bare array without `--limit`, `{items, total}` with it, and `{items, next_token, restarted, total}` with `--paginate`; v1's `NextPage` (`items`, `total`, `start`, `next_token`, `restarted`) on the seam; and "open" as the status `open`, as v1's `list --status open` reads it. RFC 0002 says so.
- Instead of: a `TicketPage` type of v2's own; the paged envelope in another key order; "open" read as "not closed", which kept a question `in_progress` in the queue.
- Topics: tickets, json, seam, v2
