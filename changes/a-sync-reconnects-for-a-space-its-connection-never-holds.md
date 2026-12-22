---
type: fix
tickets: [NXS-598]
introduced: 0.702.0-alpha.18
facade: none
---
A sync that waits for a space the device or browser was just added to no longer runs out its timeout with the space never held.

## Symptom
`nxs sync` on a second machine of an account, or a browser page waiting for the spaces it was added to, timed out with a space "not held yet", while the relay connection was up and nothing was unconfirmed.

## When
The member was added to the space while its connection was busy, such as syncing another space on a loaded machine, or just as it connected.

## Cause
The open connection never came to hold that space, though the relay held the member in it; only a new connection would have brought it.

## Fix
A wait that sees a connected database go two seconds without a space it waits for connects again, which brings every space the member is in, and waits twice as long before each further reconnect, up to 32 seconds.
