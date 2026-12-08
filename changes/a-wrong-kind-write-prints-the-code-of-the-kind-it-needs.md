---
type: feature
tickets: [NXS-282]
---
`nxs` now prints the code of the kind of space a write needs when it writes into the wrong kind, instead of `validation`.

## Problem
These refusals printed `validation`, so a script or a user could not tell a write into the wrong kind of space from any other validation error.

## Use
A refused write prints `not_a_repository_space` for a decision written into a coordination space, `not_a_coordination_space` for a repository space joined as the coordination space, and `space_kind_unknown` for a space whose kind cannot be read.
