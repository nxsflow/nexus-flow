---
type: fix
tickets: [NXS-379]
introduced: cycle
---
`nxs migrate` on a second device no longer reports a false late conflict for a field that another device's op set, and a link between items that only late ops create now lands.

## Symptom
A second device's catch-up reported a late conflict for a field the space still held as the move wrote it, when an op the second device never received had set that field. And a ticket created by late ops lacked its link to another ticket the same catch-up created later.

## When
Running `nxs migrate` on a device whose v1 replica lacked ops that the first device moved, or whose late ops created an item linked to an item they created after it.

## Cause
The catch-up compared against the fold of the ops its own replica held with records, leaving out the ops only the space's records held. And it wrote a new item's links once, at the item's first late op, when the linked item had no ticket yet.

## Fix
The catch-up reads every op of the space's records back from its recorded bytes and folds it into what it compares against; a withheld record stays out. A link or parent to an item without a ticket waits, and the change that creates that item's ticket writes it.
