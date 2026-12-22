---
type: feature
tickets: [NXS-553]
facade: changed
---
A repository space records its repository's git origin as host, org and repo, and the browser package's `spaces()` hands them out, so a board can be named `<org>/<repo>`.

## Problem
A space carried nothing that said which repository it belongs to. manufakt.io had no name for a project's board, and a second computer had no way to tell that its space and the account's existing space are copies of the same project.

## Use
`nxs init` records the remote `origin` of the repository when it creates the space. An existing space gets it the next time one of your own devices runs `nxs sync` there. Nothing else is needed, and neither command prints anything new. Only the host, the org and the repository's name are stored, never the URL. The host is lower case; the org holds every path segment but the last, such as `group/subgroup` on GitLab; the repository's name loses its `.git`. The ssh and https forms of one URL give the same parts. The record is written once and is not changed when the remote changes later. In the browser, `await engine.spaces()` answers `[{ spaceId, relayUrl, kind, name, host, org, repo }]`, where `host`, `org` and `repo` are all `null` for a space without an origin. Library embedders read it with `Engine::origin()` and the `origin` field of `ListedSpace`, a `RepositoryOrigin` whose `key()` compares two origins.
