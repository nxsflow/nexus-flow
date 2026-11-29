# 2026-11-29 · NEX-112 · mentioned-by is a TicketQuery with list's flags, and prints as list

- Decided by: coder on NEX-112
- Why: RFC 0002 gives `nxs ticket mentioned-by <key>` "with `list`'s filters" and names no seam symbol of its own for it; its seam has `Engine::tickets`, which takes "the filters of `list`". So the command is a `TicketQuery` whose new field `mentioning` names the ticket, by key or object id, as `within` names `--in`'s epic, with every flag of `list` beside it, and it prints what `Engine::tickets` returns as `list` prints it: an array of tickets, or `list`'s page object with `--limit`. An unknown key is `key_not_found`, as for `--in`. The page token's digest includes `mentioning`, so a token of one list does not answer another.
- Instead of: an `Engine::ticket_mentioned_by` symbol the RFC does not list; or printing bare keys, which would drop `list`'s filters and its page.
- Topics: tickets, mentions, nxs, seam, v2
