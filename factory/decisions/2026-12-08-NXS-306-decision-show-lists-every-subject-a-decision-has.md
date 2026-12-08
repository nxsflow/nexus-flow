# `nxs decision show` lists every subject a decision has

- Date: 2026-12-08
- Ticket: NXS-306
- Decided by: the owner (option (a))

## Decision

`nxs decision show`, and the full decision JSON, list every subject a decision has. The subjects named in `tickets` come first, in that order; the rest follow, sorted by label.

A moved v1 memory has "no ticket" as its `tickets`, and its references as subjects. `show` now lists those references, as `--ticket` already finds them.

## Not taken

- (b) Copy the references into `tickets`. This departs from RFC 0003's mapping of a memory.
- (c) Leave it. `show` and `--ticket` would keep disagreeing.
