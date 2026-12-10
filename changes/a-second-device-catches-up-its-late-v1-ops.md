---
type: feature
tickets: [NXS-187]
---
`nxs migrate` on a second device of a v1 workspace that another device already moved now catches up the ops only its replica holds, and withholds a note that a late op redacted.

## Problem
A workspace synced between devices has one replica per device. Once the first device had moved the workspace, the ops that only a second device's replica held could not reach the space.

## Use
Run `nxs migrate` on the second device. Each op only its replica holds lands in the space as one change with its migration record. Where v2 changed a value since the move, v2's value stays, and the run reports the late op's value and the space's as a late conflict. A note redacted by a late op is withheld, even when it already moved with its text: it is deleted, its body is emptied, and no migration record of the space keeps its text.
