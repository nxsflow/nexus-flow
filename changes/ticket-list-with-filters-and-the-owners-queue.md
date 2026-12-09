---
type: feature
tickets: [NEX-120]
---
`nxs ticket list` lists tickets with filters, including the owner's queue.

## Problem
There was no command in v2's `nxs` that listed tickets or narrowed them to a status, a type, an epic or the owner's queue.

## Use
`nxs ticket list` lists the unarchived tickets in key order, or in the order of `next` with `--sort rank`, narrowed by `--status`, `--type` (repeatable), `--in <epic>`, `--label`, `--assignee` and `--owner`, the owner's queue of open questions and of open tickets the owner's account holds. `--limit` cuts the list and says how long it is; `--paginate` hands out a token for the next page, which `--token` passes back. Each ticket carries its derived state, as `show` gives it.
