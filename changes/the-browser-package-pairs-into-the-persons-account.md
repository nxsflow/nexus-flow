---
type: feature
tickets: [NXS-535]
facade: breaking
---
The browser package opens a database that becomes a device of the person's account: `openForPairing(name)` gives its invitation, `waitForPairing` waits until a device of the account paired it through the relay, and `identity()` tells which account it belongs to.

## Problem
A browser database had an account of its own, which the person added to a space with `nxs member add --role app`. It could not join the person's account, so manufakt.io's connect page could not pair the browser and `nxs` in one flow (RFC 0012).

## Use
In a Dedicated Worker, `await openForPairing("connect-1")` opens the database `connect-1` on OPFS, as `openPersistent` does, but without an account: `await engine.identity()` is `null`, and `engine.invitation().invitation` is there at once, for the page to hand over. `const wait = await engine.waitForPairing({ identity, relayUrl, relayToken })` tells the relay that it waits for an answer from the account `identity`, 64 hex digits; `wait.invitation` is the invitation to hand to the pairing device, `wait.until` when the relay lets the wait lapse, and `await wait.completed()` resolves once a device of the account paired it, after which `identity()` is the account's. `await wait.withdraw()` ends the wait at once: `completed()` then rejects with `pairing-expired`, and a new `waitForPairing` works right away; withdraw it on "Try again" and on `pagehide`. A second wait while one is open rejects with `not-allowed`, an identity that is not 64 hex digits with `invalid`, and a relay that holds no mailbox for the account with `no-mailbox`. Library embedders open the same database with `Engine::open_browser_for_pairing` on wasm32, or `Engine::open_for_pairing_in_memory`, and wait with `Engine::wait_for_pairing`; a device of the account pairs a waiting one with `Engine::pair_through_relay`. Their failures are the new `Error::RelayPairing`, so an exhaustive match on `Error` needs the new arm.
