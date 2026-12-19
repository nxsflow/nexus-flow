---
type: feature
tickets: [NXS-579]
facade: none
---
The browser package's `openPersistent(name)` reopens a browser database of either kind: the account the browser created, and a database `openForPairing` made, paired or still waiting, without creating a second account space.

## Problem
manufakt.io reopens the person's account database in several places: the board, `/connect` leg 2 on every later run, and the words path on `/connect/code`. The package said a database was reopened only with the opener that made it, so the page had to remember which opener made each name, and nothing checked it.

## Use
Make a database once with the opener its kind needs: `openPersistent(name)` for an account the browser creates, `openForPairing(name)` for one that waits to be paired into another device's account. Every later open of either name is `await openPersistent(name)`: an account database keeps its account, its account space, its recovery code until the person confirmed it, and `pairThroughRelay`; a pairing database keeps the account it was paired into, or still waits for `waitForPairing`, and creates no account space of its own. Never reopen a name with `openForPairing`: an account database reopened that way would create no account space when it first pairs another device. Library embedders reopen with `Engine::open_browser` on wasm32 the same way.
