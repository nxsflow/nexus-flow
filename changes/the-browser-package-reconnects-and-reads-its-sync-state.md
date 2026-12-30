---
type: feature
tickets: [NXS-667]
facade: changed
---
The browser package can connect to the relay again at once with `reconnect()`, and `syncState()` tells how many of the person's own changes the relay has not confirmed yet.

## Problem
A phone that lost the relay connection, such as one whose page went to the background, stayed offline until the page was reloaded: a connection that dies without a close goes unnoticed for a while, and the package had no way to connect again without closing the database. A page also could not tell whether what the person wrote had reached the relay: `sync()` resolves once the spaces are caught up and does not wait for the member's own changes, since a change the relay refuses would keep it from ever resolving.

## Use
- `engine.reconnect()` drops the relay connection, or the attempt in progress, and connects at once. Call it when the tab becomes visible again or is restored, or when the network returns. The database stays open, and a running `sync()` keeps waiting on the new connection. Before the first `sync()` it connects nothing, since the first `sync()` connects. Calls at once reconnect one after another, and a closed engine rejects.
- `engine.syncState()` resolves with `{ connection, unconfirmed, error }` for the whole database: the relay connection (`"paused"` before the first `sync()`), the member's own changes the relay has neither confirmed nor refused, and the SDK's sync error by its code, or `null`. A closed engine rejects.
- Library embedders call `Engine::reconnect` and `Engine::sync_state`, which gives a `SyncState`.
