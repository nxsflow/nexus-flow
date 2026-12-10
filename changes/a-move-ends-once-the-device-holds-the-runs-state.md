---
type: fix
tickets: [NXS-425]
introduced: cycle
---
`nxs migrate` ends a run only once the device holds the run's final state, so the next `nxs migrate` catches up instead of finding the run still verifying.

## Symptom
A second `nxs migrate` right after a complete move reported the run as complete again, where it should have caught up the ops the replica holds without a record.

## When
Rarely, when the device received every record of the run from the run's relay on loopback before it heard of the change that ends the run.

## Cause
The run waited until the device held as many records as the move wrote, but not for the run's state, which ending the run writes as a change of its own.

## Fix
The run also waits until the device holds the run's state as the move wrote it last.
