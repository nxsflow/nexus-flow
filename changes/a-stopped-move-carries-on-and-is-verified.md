---
type: feature
tickets: [NXS-186]
---
The move from v1 can run again and carries on where a stopped run ended, and every run ends with a check against v1.

## Problem
A move from v1 that stopped part-way could not be resumed, and nothing checked that the space matched v1 once a run ended.

## Use
Run the move again: a run that stopped carries on from the op after the last one it wrote and gives the space an uninterrupted run gives, a complete run reports `already_complete`, and an undone run is followed by a new one. Every run ends with a check of tickets, notes, memories, decision files, closed items and records against v1; a difference sets the run to `verificationFailed`, lists the v1 and the space value, and later runs refuse with `verification_failed`.
