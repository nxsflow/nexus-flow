---
type: feature
tickets: [NXS-509]
facade: none
---
The browser package's `sync` reports what it waits on after each turn, so a page can show why a sync does not finish instead of only that it waits.

## Problem
`engine.sync` waited in silence: while the space was not caught up, the page saw nothing until the promise settled, so it could only say "waiting", even when the relay connection kept failing.

## Use
Pass `onStatus` to `sync`: `engine.sync({ spaceId, relayUrl, relayToken, onStatus: (status) => console.log(status) })`. After each turn the space is not caught up yet, it gets `{ spaceId, connection, error, held, initialSyncComplete, behind, unconfirmed, lastError, errorTurns }`: the relay connection (`connected`, `connecting`, `offline`, `paused` or `none`), the SDK's sync error code of that turn, whether the database holds the space yet, whether a pull reached the relay's head, how many relay positions are not folded yet, and this member's unconfirmed changes. `lastError` keeps the last error any turn reported, also over the turns between while the SDK reconnects, and `errorTurns` counts the turns that reported it. The option is optional; a sync without it behaves as before. The package's types name the options `SyncOptions` and the status `SyncStatus`.
