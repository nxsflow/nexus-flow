---
type: feature
tickets: [NXS-676]
facade: changed
---
`@nexus-flow/browser` reads the requests between repositories and lets a person decide them.

## Problem
The web app's factory page can't show a project's requests, who asks for what, their state and history, or let the owner accept or decline one (RFC 0009).

## Use
Each call names the coordination space and the repository it acts for, by its record's name, as `repositories(spaceId)` lists it:

- `requests(spaceId, repository, filter?)` lists the repository's requests, incoming and outgoing, that are `open` or `accepted`, as `nxs request list` does. The filter takes `direction`, `status` and `all`.
- `request(spaceId, repository, request)` gives one request by key or object id, with its `body`, its `thread` oldest first, whose `status` entries are its history, and the repository's `tickets` for it. It resolves `null` for a request the space doesn't hold.
- Each request carries `transitions`, what the named repository may take on it now.
- `requestAccept(…, comment?)`, `requestDecline(…, reason)`, `requestDone(…, comment?)` and `requestReopen(…, reason)` write as `nxs request` does. Decline and reopen need a reason. `requestComment(…, body)` adds a comment.
- A move the rule doesn't allow rejects with `request-transition-not-allowed`, with the request's `status`, the `transition` asked for and `bySide`. A request the space doesn't hold, or a write on a space that is no coordination space, is `not-found`. An empty reason or body, an unknown repository name or filter is `invalid`.
- `onChange` names `requests` when a request was opened, changed its status or got a comment.

A request's `openedBy` and a thread entry's `author` are a `Person`, never a member id. Every `Person` the package gives, the board's included, gains `memberKind`: `device` for a person's device, `agent` or `subAgent`. With its tag and role, a page writes "pm (yr)" or "owner".

On the library seam, the board's `Person` gains `member_kind`. `Engine::request` reads the tickets of the repository it acts for, where it read the first repository space the database holds.
