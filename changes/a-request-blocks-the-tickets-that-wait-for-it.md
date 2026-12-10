---
type: feature
tickets: [NXS-163]
---
A ticket linked to a request addressed to another repository is now blocked until that request is `done`.

## Problem
A ticket that waited for another repository's request looked ready although the work it needed was not done.

## Use
Such a ticket is blocked, with the flag `waits_for_request`, until the request is `done`. A ticket that serves its request is never blocked by it. A reader that does not hold the request reads its status from a copy of it in an ad-hoc space, and with neither sees the ticket blocked.
