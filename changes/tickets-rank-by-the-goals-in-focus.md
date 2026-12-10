---
type: feature
tickets: [NXS-148]
---
Tickets show their focus, and `nxs ticket next` ranks work by the goals in focus.

## Problem
`nxs ticket next` ignored the goals in focus, so work for the first goal did not come first.

## Use
A ticket shows its focus: `direct` when it serves a goal in focus, `inherited` through its epic or as an unresolved dependency of such a ticket, `none`, or `null` for a reader without the coordination space, and `focus_goal`, the first goal in the order it serves or inherits, with its position. `nxs ticket next` ranks goal 1's work first, then goal 2's, then the rest, after claimed work and before priority. `nxs ticket list --focus` lists the tickets in focus in the order of their goals, and `--goal <goal>` the tickets that serve one goal.
