---
type: feature
tickets: [NXS-340]
---
Run as a session (`NXS_SESSION`), v2's `nxs prime` prints who the session is before the decisions in force.

## Problem
`nxs prime` did not tell a session its role or its ticket.

## Use
`nxs prime` reads the role block only from the session's role record: `role`, `role_file` (`factory/roles/<role>.md`), `ticket` (the record's ticket reference, or `null`) and `ticket_key` (that ticket's key from the local copy, or `null`). They come as keys before `decisions` in JSON, under "# Role" in Markdown, and first on the screen. The Markdown and the screen show the ticket's key, or its reference when the local copy does not hold it, and no ticket line when the record names none. A device, or a session without a role record, prints the decisions as before, and `decisions` is unchanged. The library gains `Engine::session_role`.
