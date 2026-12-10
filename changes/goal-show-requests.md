---
type: feature
tickets: [NXS-430]
facade: changed
---
`nxs goal show` lists the requests that serve the goal.

## Problem
`nxs goal show` printed `requests: []` for every goal, so a goal's view showed the tickets of this repository that serve it, but not what the group's repositories asked each other for it.

## Use
`nxs goal show <goal>` prints `requests`: every request of the coordination space that names the goal, in every status (`open`, `accepted`, `declined` and `done`), each as `nxs request list` prints one, with its `status` and its `direction` as the checkout's repository sees it, oldest first. With `--md`, the "Requests" section names each with its key, title, status and the repositories it goes between. `nxs goal status` and `nxs goal edit` print the requests the same way. On the library seam, `GoalDetail` gains `requests`, a list of `Request`.
