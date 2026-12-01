# 2026-11-30 · NXS-160 · `nxs request create` and `comment` print the request as `show` does

- Decided by: coder on NXS-160
- Why: RFC 0009 fixes the JSON of `list` and `show` but not what `create` and `comment` print. Both print the request as `nxs request show` prints it, as `nxs goal add` prints the goal as `show` does (NEX-274) and `nxs ticket ref` prints the ticket (NXS-116): the caller sees the new key, the thread with the new entry, and the repository's tickets, in one shape. Their seam counterparts return the same `RequestDetail`. `show` prints the keys of a `list` row, then `body`, `thread` and `tickets`; `tickets` is `null` when the database holds no repository space.
- Instead of: printing only the new request's row, or only the new thread entry.
- Topics: requests, output, cli, seam, v2
