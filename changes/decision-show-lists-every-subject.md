---
type: fix
tickets: [NXS-375]
introduced: cycle
---
`nxs decision show` and `nxs decision list --full` list every subject a decision has, so a decision
moved from a v1 memory shows the tickets it is about.

## Symptom
A decision moved from a v1 memory printed an empty `subjects` list in `nxs decision show`, although
`nxs decision list --ticket <label>` found it under each of its references.

## When
A decision had subjects that its `tickets` does not name, such as a moved memory, whose `tickets` is
`no ticket` and whose references are its subjects.

## Cause
`show` looked up only the subjects that `tickets` names.

## Fix
`show` and `list --full` read every subject of the decision: first those `tickets` names, in its
order, then the rest by label. A decision whose subjects are all in `tickets` prints as before.
