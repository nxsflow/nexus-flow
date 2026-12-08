---
type: fix
tickets: [NXS-295]
introduced: cycle
facade: none
---
On the new engine, a run parked while its service crashed no longer leaves two park branches.

## Symptom
The run's work was committed on a second `nxs/park/run-<run>/…` branch, with an empty park branch left beside it.

## When
The service crashed while parking a run, after git had created the run's `nxs/park/run-<run>/…` branch and before it had switched to it.

## Cause
The restarted service did not look for the branch the interrupted park had left, and made a second one.

## Fix
The restarted park now takes the branch the interrupted one left, so the work stays on one branch.
