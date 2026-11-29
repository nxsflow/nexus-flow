# 2026-11-29 · NEX-120 · nxs ticket list prints v1's shapes, and a table with --md

- Decided by: coder on NEX-120
- Why: RFC 0002 keeps v1's flag names and gives the record of a ticket in `list`, but not the shape around it. `nxs ticket list` prints what v1's `list` printed: an array of tickets without `--limit`; with it, `{"items", "total"}`; with `--paginate` also `next_token` (`null` on the last page) and `restarted`. Each ticket has the keys of a ticket in `list`, the first keys of `show`'s record. The Markdown is a table with the key, type, status, priority (`P0` to `P4`, `-` when unset) and title, a `|` in a title escaped, with the total, the token and the restart as a list below it when the JSON has them. Without `--status` every status is listed, as v1's `list` listed closed items too; `--in` lists an epic's children, as the RFC reads it through `byParent`; `--assignee` matches the stored text exactly.
- Instead of: an object around every answer, which would break v1's readers of a plain array; v1's `--in` with the contributors too, which the RFC's index does not read.
- Topics: tickets, json, cli, v2
