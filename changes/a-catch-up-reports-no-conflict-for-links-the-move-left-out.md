---
type: fix
tickets: [NXS-418]
introduced: cycle
---
`nxs migrate` on a second device no longer reports a false late conflict when a late op changes a link or parent to an item v1 holds no row for.

## Symptom
The catch-up reported a `late_conflict` on `dependsOn`, `contributesTo`, `mentions` or `parent` of a ticket whose link the space had never held, when a late op removed that link or replaced that parent.

## When
Running `nxs migrate` on a second device whose late ops change a link or parent that v1 held to an item it has no row for.

## Cause
The move leaves such a link out, since a ticket can link only to a ticket. The catch-up still compared the space's ticket with v1's fold, which holds the link, so the two never matched.

## Fix
The catch-up compares the space's ticket with what the move could write: a link or parent to an item without a ticket is left out of the comparison. A late parent that replaces such a parent now lands.
