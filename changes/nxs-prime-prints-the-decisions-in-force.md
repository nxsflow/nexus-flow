---
type: feature
tickets: [NEX-130]
---
`nxs prime` prints the index of the decisions in force.

## Problem
A session did not get the rules in force from `nxs prime`, and had to look them up itself.

## Use
`nxs prime` prints the lines `nxs decision list --current` prints, under `decisions` in JSON and under the heading "Decisions in force" with `--md`. A line says ` · not yet on main` where its code is not on main yet. It reads the local copy only and writes no file.
