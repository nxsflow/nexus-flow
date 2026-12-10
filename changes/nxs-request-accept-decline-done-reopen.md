---
type: feature
tickets: [NXS-161]
---
`nxs request accept`, `decline`, `done` and `reopen` move a request through its statuses.

## Problem
A request could be created, listed and commented on, but not moved through its statuses.

## Use
`nxs request accept <request>` and `nxs request done <request>`, each with an optional `--comment`, and `nxs request decline <request> --reason <text>`, move a request addressed to the repository; `nxs request reopen <request> --reason <text>` reopens a declined or done request the repository asked. Each follows RFC 0009's table: accept takes an open request, decline an open or accepted one, done an accepted one, and reopen a declined or done one. Any other move, or one the other side takes, fails with `request_transition_not_allowed`, naming the request's status and the move; a decline or a reopen without a reason fails with `validation`. Each move writes an entry of kind `status` into the request's thread and prints the request as `nxs request show` does. A role session is refused with `forbidden`. The library seam has `Engine::request_transition`.
