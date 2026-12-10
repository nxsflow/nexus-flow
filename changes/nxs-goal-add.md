---
type: feature
tickets: [NEX-145]
---
`nxs goal add` adds a goal to the repository's coordination space; a goal an agent adds is `proposed`.

## Problem
There was no command to add a goal.

## Use
`nxs goal add --title <text>` adds a goal with a key such as `cb.1`, and takes `--description` or `--description-file`, `--reached-when` and `--owner`. A person's device adds it `later`, or in focus with `--focus`, last in the order or placed with `--before` or `--after` a goal in focus. A goal an agent such as pm adds is `proposed`, and `--focus` fails with `goal_change_needs_a_person`. Without a coordination space it fails with `no_coordination_space` and names `nxs space create-coordination`. It prints the goal as `nxs goal show` will.
