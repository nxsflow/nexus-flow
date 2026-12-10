---
type: feature
tickets: [NXS-164]
---
`nxs request watch` prints the repository's open and accepted requests and then every change to them as it arrives.

## Problem
A session had no way to notice a new request or a change to one without polling `nxs request list`.

## Use
`nxs request watch` prints the open and accepted requests, then one JSON line per change to the repository's requests, their threads and the requests its tickets link, as the change reaches the local copy: `{change, origin, request, entry}`. With `--once` it exits with status 0 after the first change another member made, so a framework that wakes a session when a background command exits wakes it on a new request. `Engine::request_watch` gives the same events to the library.
