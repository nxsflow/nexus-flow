---
type: feature
tickets: [NXS-162]
---
`nxs request link` and `nxs request unlink` link a ticket of the repository to a request, and a ticket's JSON now names its request.

## Problem
A ticket could not be linked to the request it serves or waits on.

## Use
`nxs request link <request> <ticket>` links a ticket of the repository to a request, and `nxs request unlink <ticket>` clears it. Both print the ticket as `nxs ticket show` does. A ticket's JSON now names its request with `id`, `key`, `relation` (`serves` when the request is addressed to the ticket's repository, `waits` otherwise) and `status`; a reader that cannot read the request, such as a role session, sees its `id` and `null` for the rest. When the request serves a goal and the ticket serves none, linking makes the ticket serve that goal too. `nxs request show` lists the linked tickets with their "done" and "on main".
