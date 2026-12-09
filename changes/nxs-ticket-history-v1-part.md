---
type: feature
tickets: [NXS-190]
---
`nxs ticket history <key>` prints a ticket's history; a ticket moved from v1 lists every v1 op from its migration records.

## Problem
A ticket moved from v1 kept no visible history in v2: its v1 ops were only in the migration records, with no command to read them.

## Use
`nxs ticket history <key>` lists the v1 ops oldest first, each with its v1 author, time, kind of change and what the move did with it. JSON prints `{key, id, v1_id, v1, waits_for}`, each op as `{position, origin, kind, author, wall_clock, lamport, site, outcome}` with `site` as a string, since v1's site is wider than a JavaScript number holds exactly; `v1` is `null` for a ticket made in v2, and `waits_for` is `"R6"`: the changes made in v2 are listed once NoCentralDB says who signed a change. `--md` prints one line per op. `Engine::ticket_history` returns the same.
