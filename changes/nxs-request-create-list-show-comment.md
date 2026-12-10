---
type: feature
tickets: [NXS-160]
---
`nxs request create`, `list`, `show` and `comment` let a repository ask another repository of the group for work and follow the request.

## Problem
A repository had no way in `nxs` to ask another repository of the group for work.

## Use
`nxs request create --to <repository name> --title <text>` asks another repository of the group for work, with `--body` or `--body-file` and `--goal`; the request gets a key such as `cb.3` and is `open`. `nxs request list` lists the repository's requests, incoming and outgoing, that are open or accepted: those that serve a goal in focus first, then oldest first; `--incoming`, `--outgoing`, `--status` and `--all` narrow or widen it. `nxs request show <request>` shows a request with its thread and the repository's own tickets for it, and `nxs request comment <request> --body <text>` adds to its thread. A request to a repository that left the group fails with `conflict`, and a role session is refused every request command with `forbidden`. Each command has its counterpart on the library seam.
