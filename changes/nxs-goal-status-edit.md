---
type: feature
tickets: [NXS-146]
---
`nxs goal status` sets a goal's status, and `nxs goal edit` changes a goal and moves it in the focus order.

## Problem
Once added, a goal's status, fields and place in the order could not be changed.

## Use
`nxs goal status <goal> <status>` sets a goal's status to `proposed`, `focus`, `later`, `reached` or `dropped`, with `--comment` for the reason. A goal that goes into focus goes last in the order, or next to a goal in focus with `--before` or `--after`; one that leaves focus loses its place and comes back last. `nxs goal edit <goal>` changes `--title`, `--description` or `--description-file`, `--reached-when` and `--owner`, and moves a goal in focus with `--first`, `--last`, `--before` or `--after`. A move writes that goal alone. Only a person's device sets a status other than `proposed` or moves a goal; an agent such as pm fails with `goal_change_needs_a_person`. No command deletes a goal: a `dropped` goal stays readable. Both print the goal as `nxs goal show` will.
