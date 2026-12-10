---
type: feature
tickets: [NEX-119]
---
`nxs ticket show` derives `ready`, `blocked` and `deferred` and the flags `cycle`, `holder_gone` and `pr_closed_unmerged`.

## Problem
`nxs ticket show` did not say whether a ticket was ready to take up or what blocked it.

## Use
`nxs ticket show` prints `ready`, `blocked`, `deferred`, the flags and `dependents`, the tickets that depend on it. A dependency blocks until it is done and on main, or closed as canceled or replaced, or deleted; a ticket in a dependency cycle is flagged and blocked. Without a checkout, readiness behind a done dependency is `null`.
