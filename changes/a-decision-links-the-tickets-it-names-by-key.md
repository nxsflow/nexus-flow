---
type: feature
tickets: [NXS-239]
---
`nxs decision add --ticket` accepts ticket keys such as `ka.42` and key ranges such as `ka.13..ka.23`, beside ticket ids such as `NEX-22`, and links the decision to the ticket a key names.

## Problem
A decision could not be linked to a ticket of the repository space by its key: the tickets a decision named stayed labels only.

## Use
Pass a key or a key range to `nxs decision add --ticket`, for example `--ticket ka.42` or `--ticket ka.13..ka.23`. A key that names exactly one ticket of the repository space links the decision to that ticket, so `subjects[].object` names the ticket and `status` reads `ok` in `nxs decision add` and `nxs decision show`. A key no ticket holds, a key two tickets hold, and a ticket id such as `NEX-22` stay label only.
