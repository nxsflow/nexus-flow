---
type: feature
tickets: [NXS-547]
---
The browser package's `tickets()` lists the tickets in the order `nxs ticket next` ranks by, and gives each ticket its `rank` in that order across the space.

## Problem
`await engine.tickets(spaceId)` listed each project's tickets and the tickets of no epic in key order, so a board showed ten P3 tickets before the first P2, and a page that put the tickets of several projects into one lane had nothing to sort them by but rules of its own.

## Use
The projects, each project's `tickets` and `unassigned` now come in the order `nxs ticket list --sort rank` gives: status, claimed work first; the goal in focus; priority, an unset one after P4; type; due date; then the key. Each `TicketItem` carries `rank`, its position in that order among every unarchived ticket of the space, 0 first; sort a lane that spans projects by it. Epics take positions too, so within a project the numbers rise but can skip.
