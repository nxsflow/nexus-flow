---
type: feature
tickets: [NEX-100]
---
`nxs session start` and `nxs session end` start and end a role session as pm's sub-agent.

## Problem
pm could not start a role session's member as a sub-agent, nor end it and delete its database and keys.

## Use
`nxs session start` starts a role session's member as a sub-agent, with its database and key file under `sessions/<session id>/` in the data directory, and prints `session`, `member` and `invitation`: the invitation pm adds with `nxs member add`, which holds nothing secret. `member` is `null` until the member's id can be known before pm adds it. `nxs session end` ends the session `NXS_SESSION` names and deletes its database and keys; while the member has unconfirmed writes or still holds a space, it refuses and deletes nothing. `Engine::session_start` and `Engine::session_end` do the same through the library.
