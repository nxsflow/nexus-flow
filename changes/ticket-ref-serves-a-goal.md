---
type: feature
tickets: [NXS-147]
---
`nxs ticket ref <key> --serves <goal>` names a goal of the coordination space that the ticket serves, and a ticket's references to goals show the goal's status.

## Problem
A ticket could not name the goal it serves; `--serves` was refused.

## Use
`nxs ticket ref <key> --serves <goal>` takes the goal's key or object id and labels the reference with the goal's key and title. A second `--serves` to the same goal fails with `goal_already_served`. Each reference to a goal in a ticket's `references` now shows `goal_status`, the goal's status or `null` for a reader who cannot resolve it, and `current`, whether the goal belongs to the coordination space `nexus-flow.toml` names.
