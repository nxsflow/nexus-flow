---
type: feature
tickets: [NXS-310]
---
`nxs session end` now ends a session that has a relay of its own.

## Problem
A session with a relay of its own could not be ended: `end` refused while the session held a space or had unconfirmed writes.

## Use
`nxs session end` leaves every space the session is a member of, including its ad-hoc space, then waits until the relay has confirmed the session's writes, and only then deletes the session's database and keys. `--timeout <seconds>` bounds the wait. If the wait times out, `end` is refused with `conflict` and keeps the database and keys; run it again once the relay is reachable. A session that is the last admin of a space it holds is refused with `conflict` and leaves no space. A session without a relay is refused as before while it holds a space or has unconfirmed writes.
