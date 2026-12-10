# 2026-11-29 · NEX-267 · `search` lists open tickets of unknown readiness after the deferred ones

- Decided by: Carsten
- Why: An open ticket's readiness is `null` for a reader who can resolve neither the request it waits for nor a copy of it, a state v1's `nxf search` did not have. `nxs ticket search` lists such tickets after the deferred ones and before the closed ones: they are open but not known to be workable. RFC 0002, "Commands, JSON and the seam", says so.
- Instead of: (b) listing them with the blocked ones.
- Topics: tickets, search, v2
