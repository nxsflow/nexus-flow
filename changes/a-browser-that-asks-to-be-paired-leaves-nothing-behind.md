---
type: feature
tickets: [NXS-608]
---
A browser that asks by itself to become a device of the person's account now leaves nothing behind: once its request is withdrawn, declined or lapsed, or at the next load while it still waits, the browser package deletes the database it opened for the request.

## Problem
A signed-in browser that is not yet a device of the person's account asks to be paired by itself (RFC 0012): manufakt.io's page opens a database for pairing, posts one request and shows the two words. When the request ended without an accept, the database stayed in the browser. `discardPairing` refused to delete it once the request was declined, had lapsed or was already withdrawn, and a database that an earlier load left waiting was reopened as it was, whose member could not post a new request until the old one lapsed.

## Use
The page opens with `openForPairing(name)`, posts with `engine.requestPairing({ identity, relayUrl, relayToken })`, shows `request.until` and the words of `request.challenged()`, and calls `request.withdraw()` on `pagehide`. `request.withdraw()` withdraws the request and deletes the database. `request.completed()` resolves once a device of the account accepted; when it rejects with `pairing-declined`, `pairing-lapsed`, `pairing-withdrawn` or `pairing-not-waiting`, the database is already deleted, and "Ask again" opens a new one with `openForPairing(name)`. `discardPairing(engine)` now works in every state the request ended in. At the next load, `openForPairing(name)` deletes a database an earlier load left waiting and makes a new one, a new member whose request the relay takes at once. That earlier load's request cannot be withdrawn any more: it stays listed on the account's devices until it lapses, at most 10 minutes after it was posted. A database a device of the account accepted, also while the page ended its request, is never deleted: it stays a device. In a window without OPFS, `openForPairing` rejects with `storage-unavailable` and nothing is posted.
