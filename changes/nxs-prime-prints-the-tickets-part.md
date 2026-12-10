---
type: feature
tickets: [NXS-345]
---
v2's `nxs prime` now prints the tickets part the role file's `prime` block chooses, between the role block and the decisions.

## Problem
`nxs prime` printed no tickets part: a session had to run `nxs ticket next` or `nxs ticket show` itself to see its work.

## Use
`tickets: next` prints what `nxs ticket next --limit <limit>` prints, with the block's `limit` or 7, as `tickets: {kind: "next", limit, next}` in JSON and under "Next tickets" in Markdown and on the screen. `tickets: own` prints what `nxs ticket show <ticket_key>` prints for the session's ticket, as `tickets: {kind: "own", ticket}` and under "Your ticket". When the role record names no ticket, or the ticket is not in the local copy yet, `ticket` is `null` and a line under the heading says which; `nxs prime` does not sync to fetch it.
