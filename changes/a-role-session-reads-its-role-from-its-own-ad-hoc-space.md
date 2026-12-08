---
type: feature
tickets: [NXS-342]
---
A role session now reads its role and ticket from a record in its own ad-hoc space, so it cannot change its role by writing to the repository space.

## Problem
A session's role record lived where the session itself could write, so a session could change its own role.

## Use
`nxs member add` for a role session also creates the session's own ad-hoc space, adds the session there as a reader and writes its role record there. `nxs prime` reads a session's role and ticket only from that record. `nxs member remove` removes the session from its ad-hoc space too.
