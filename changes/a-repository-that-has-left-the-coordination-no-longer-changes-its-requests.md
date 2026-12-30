---
type: fix
tickets: [NXS-679]
introduced: 0.700.0
facade: changed
---
A repository that has left the coordination no longer changes its requests.

## Symptom
A repository that had left the coordination space could still accept, decline, mark done, reopen and comment on its requests, and open new ones.

## When
After `nxs space leave-coordination`, through a client that acts for a repository it names, as the library seam and the browser package do. In the repository's own checkout, `nxs` no longer opens the coordination space for the device, which refused these commands already.

## Cause
Only a new request *to* a repository that had left was refused; nothing checked the repository a change was acted for.

## Fix
Acted for a repository that has left the coordination space, `create`, `accept`, `decline`, `done`, `reopen` and `comment` are refused with `conflict` and write nothing. In the browser package, its requests show empty `transitions`. The other repositories of the group still read the requests and comment on them.

On the library seam, the request errors gain `ActingRepositoryLeft`, which `Engine::request_create`, `request_transition` and `request_comment` return.
