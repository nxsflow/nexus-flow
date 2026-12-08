---
type: feature
tickets: [NXS-367]
---
`nxs ticket history` in a terminal prints a screen of its own, one line per change.

## Problem
In a terminal, `nxs ticket history` printed the same lines as `--md`, including every field-by-field line v1 wrote when it created a ticket.

## Use
Run `nxs ticket history <key>` in a terminal: each change is one line with its time in your local zone to the minute, its author and a plain name such as "title changed", and v1's creation lines fold into one "created" line. `--md` and `--json` are unchanged.
