---
type: fix
tickets: [NXS-380]
introduced: cycle
facade: none
---
`nxs migrate --undo` supersedes only the decisions its own run wrote, and a run's report counts
only the memories it moved.

## Symptom
Undoing one move also took out of force decisions that a later move into the same space had
written, and the report of the later move counted the earlier move's memories and decision files
as its own memories.

## When
Two runs had moved into one repository space, for example a workspace moved with `--from` after
the repository's own, and the later run's migration member had taken the ticket tag the earlier
run's member freed.

## Cause
The undo and the report found a run's migration members by the tag of the run's member, and a tag
is free again once a run ends.

## Fix
A run keeps the list of the migration members it wrote through, the one that started it and each
one a carried-on run or a catch-up added, and the undo and the report read that list.
