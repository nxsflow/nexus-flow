---
type: fix
tickets: [NXS-630]
introduced: 0.703.0-alpha.9
facade: breaking
---
A device that pairs a new one now catches up on the account's spaces first, so the new device joins every space of the account in the pairing, also those the pairing device had not synced yet.

## Symptom
A device paired by a device that had been offline, such as a browser that was closed for a while, or a computer that had not synced running `nxs member requests` or `nxs sync`'s setup, got only the spaces the pairing device held on disk. The account's other spaces reached it later, and only if the pairing device stayed open long enough; if it closed first, the new device lacked them until another device of the account came online.

## When
The pairing device accepted a device's request by two typed words (`nxs member requests`, the browser package's `accept`), or paired another device through the relay (the browser package's `pairThroughRelay`, or the desktop pairing the browser in `nxs sync`'s setup), before it had synced a space another device of the account had made meanwhile.

## Cause
NoCentralDB adds the new device to the spaces the pairing device holds when it pairs; a space it has not synced yet comes only through a later add from the pairing device.

## Fix
Before it pairs a device, the pairing device waits until it holds every space the relay names to it, each caught up, for up to a minute. One that does not catch up in time pairs nothing and says so, naming the spaces still behind: `nxs` fails with `timeout`, the browser package rejects with `relay`, and the request stays open to try again. An agent's request, a pm session's, is accepted as before, into the spaces it is named for. For an embedding consumer of `nexus-flow-facade`, `PairingError`, `PairingRequestsError` and `DeviceJoinError` gain `NotCaughtUp`, and `Engine::accept_account_request` accepts a request with the catch-up.
