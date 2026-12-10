# 2026-12-10 · NXS-149 · A goal's tickets are the ones ticket list --goal lists

- Decided by: coder on NXS-149
- Why: RFC 0005 counts "this repository's tickets with a current `serves` reference" in `nxs goal list` and lists them in `nxs goal show`, but does not say whether a deleted or archived ticket, or a ticket with two concurrent references to one goal, counts. `nxs goal show` takes its tickets from the store's ticket list with the `goal` filter, so they are exactly what `nxs ticket list --goal <goal>` prints, in key order: each ticket once, none deleted or archived. `nxs goal list` counts the same set through `byTarget`, without deriving every ticket. A reference into the current coordination space is current by construction, since `byTarget` looks the goal up by its space id and object id.
- Instead of: counting every `serves` reference, archived tickets and duplicates included, which would make the count of `list` differ from the length of `show`'s list and from `nxs ticket list --goal`.
- Topics: goals, tickets, cli, v2
