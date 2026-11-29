# 2026-11-29 · NEX-260 · `archive` and `unarchive` print v1's shape, and an ambiguous key refuses the batch

- Decided by: Carsten
- Why: RFC 0002 did not say what `nxs ticket archive` and `unarchive` print. They print v1's `nxf archive --json` shape with keys in place of v1's ids, `{archived|unarchived, results}` with `results` as `{id, status, reason}` and v1's reason codes, and exit 0 once the batch has run, as agents already read it and as for `list` (NEX-256). v1 had no ambiguous keys; an ambiguous key now refuses the whole batch with `ambiguous_key` before anything is written, so a batch is never half done. RFC 0002, "Commands, JSON and the seam", says so.
- Instead of: another shape; archiving the rest of a batch and reporting the ambiguous key in `results`.
- Topics: tickets, json, cli, v2
