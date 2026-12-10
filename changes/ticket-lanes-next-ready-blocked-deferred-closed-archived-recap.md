---
type: feature
tickets: [NEX-121]
---
`nxs ticket next`, `ready`, `blocked`, `deferred`, `closed`, `archived` and `recap` are v1's lanes, with v1's flags.

## Problem
v2's `nxs` had none of v1's lanes, so there was no command that showed the work to take up now.

## Use
`next` shows the work to take up now: the claimed tickets that can close, each started epic with its open children, then the ready rest, each in the order of status, priority, type, due date and key, and leaves out the children of a blocked epic; `--now`, `--type`, `--in`, `--label`, `--sort`, `--limit`, `--paginate` and `--token` work as for `list`. `ready` (with `--now` and `--sort`), `blocked` and `deferred` show the open tickets of each state, `closed` and `archived` the newest first, and `recap` the ten newest closes, archived ones included, or `--limit` of them from `--since` on.
