---
type: feature
tickets: [NXS-309]
---
`nxs session invitation` prints a session's invitation again.

## Problem
The invitation was printed only once, by `nxs session start` or `nxs session complete-pairing`, so a lost output meant pairing pm all over again.

## Use
`nxs session invitation` prints the invitation of the session `NXS_SESSION` names again, in the shape `nxs session start` and `nxs session complete-pairing` printed it (`session`, `member`, `invitation`). It works for a role session and for a paired pm; a pm still waiting to be paired is refused with `conflict` and told to run `nxs session complete-pairing` first. `Engine::session_invitation` does the same through the library.
