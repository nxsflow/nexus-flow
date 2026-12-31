---
type: fix
tickets: [NXS-686]
introduced: 0.702.0-alpha.17
facade: breaking
---
A device that pairs another now waits until the relay confirmed what the pairing wrote, so the new device gets the account's spaces although the pairing device closes right after.

## Symptom
After `nxs member requests` accepted a new device's request, the new device was in the account but held none of its spaces until the old device synced again. A browser page that paired a device with `pairThroughRelay`, or accepted a request, and closed at once could leave the new device without them for good when its database lived in memory.

## When
Whenever the pairing device closed before the relay had taken the pairing's changes: `nxs member requests` always ends right after the accept; `nxs sync`'s setup ends so only when it stops between the pairing and its sync, such as the space menu left with Esc.

## Cause
The pairing calls returned as soon as NoCentralDB had paired the device. The new device's memberships of the account's spaces, and a session's records, were still in the pairing device's database, unconfirmed, and reach the new device only through the relay.

## Fix
Each pairing (through the relay with the scanned invitation, an accept of a request, a session added) now waits until the relay confirmed this database's changes, for at most 30 seconds. A wait that ends first is no error, since the pairing happened: `nxs member requests` then prints a line to run `nxs sync` on this device before closing it, and its JSON carries `unconfirmed`, with `refused` for the spaces whose changes the relay refused. The browser's `pairThroughRelay` keeps resolving with the member id; the page reads `syncState().unconfirmed`. In the store, `DevicePaired` and `pairing_requests::Answered` (the facade's `PairingAnswered`) gain `confirmation: Confirmation` (the facade's `PairingConfirmation`), with `unconfirmed` and `refused`.
