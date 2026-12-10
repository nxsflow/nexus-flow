---
type: fix
tickets: [NXS-389]
introduced: cycle
---
A move from v1 that is stopped right after it starts is now carried on, not started anew, and two moves on one device take turns.

## Symptom
A second `nxs migrate` after a move that was killed at its start began a new run. The stopped run's migration member stayed in the repository space with its tag, and the workspace's marker named a run the space did not hold.

## When
The move was stopped, by a crash or a kill, after its migration member wrote the run but before the device received it.

## Cause
The move went on as soon as its migration member had written the run, without waiting for the device to hold it.

## Fix
A run starts only once the device holds it, so a run stopped at any point after that is carried on. A run killed before that leaves its migration member behind, and the next run of the same workspace removes it. Two runs of `nxs migrate` on one device take turns: the second waits, and says so on stderr.
