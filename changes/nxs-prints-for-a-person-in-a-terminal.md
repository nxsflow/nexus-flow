---
type: feature
tickets: [NXS-330]
---
v2's `nxs` prints for whoever reads it: a screen for a person in a terminal, and JSON exactly as before when piped or run by an agent.

## Problem
`nxs` printed JSON in a terminal too, which is written for an agent, not for a person.

## Use
In a terminal, `nxs` prints a screen for a person, with errors as three lines (what failed, what to do, the code) and warnings as `! <text>`. Piped or run by an agent, it prints JSON exactly as before. `--json` and `--md` choose JSON or Markdown in a terminal too, `-v` shows the fields the terminal view hides, and `NO_COLOR` or `TERM=dumb` turns colour off.
