---
type: feature
tickets: [NXS-152]
---
nexus-flow can now compute a status note's health from the goals in focus.

## Problem
A status note's health had to be judged by hand: nothing derived it from the goals in focus and the work on them.

## Use
Each goal in focus gets a verdict from its tickets in this repository: on track, at risk, off track, or no work here. The note takes the worst verdict among the goals with work here, or says why it has none.
