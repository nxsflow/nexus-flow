---
type: feature
tickets: [NXS-551]
facade: changed
---
One engine of the browser package syncs and reads every space its database holds, and lists each with its kind and name.

## Problem
A device of the person's account is a member of every space the account's devices administer, so one browser database holds several spaces. The browser package read only the first space it synced: `sync` and `tickets` refused any other, and a persistent database opens in only one engine at a time, so a page could not show several spaces of one account.

## Use
`await engine.sync({ relayUrl, relayToken })`, without `spaceId`, waits until every space the relay told the member of is caught up; `sync({ spaceId, relayUrl, relayToken })` still waits for one space, now any of them. `await engine.tickets(spaceId)` reads the board of any space the database holds, and `onChange(listener)` calls `listener(spaceId)` once for each space whose board a sync changed. `await engine.spaces()` answers `[{ spaceId, relayUrl, kind, name }]`: `kind` is `repository`, `coordination` or `ad-hoc`, or `null` when not known, and `name` a repository space's name as a coordination space the database holds records it, else `null`. Library embedders get the same through `Engine::all_caught_up`, `Engine::read_space` and `Engine::listed_spaces`.
