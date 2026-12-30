---
type: fix
tickets: [NXS-636]
facade: none
introduced: cycle
---
nexus-flow now runs on NoCentralDB 0.7.0-beta.3, and a device that pushed large texts and a session that ends with refused changes no longer wait on the SDK.

## Symptom
A device that had just written the factory's texts could stay behind and time out before pairing. `nxs session end --discard-refused` kept the database, with one unconfirmed change, instead of ending the session.

## When
On NoCentralDB 0.7.0-beta.1, after a device pushed a change too large to come inline, such as a factory text, or pushed one to a relay that did not know the space.

## Cause
The SDK pulled a large change only in its next round, minutes later on an idle connection (NOC-1057), and a large push to a relay that did not know the space ended the push without a refusal (NOC-1058).

## Fix
The pin moves to NoCentralDB 0.7.0-beta.3, on crates.io and npm alike, which pulls such a change in the same round and refuses such a push. The pairing wait's stop-gap reconnect is gone again. The relay speaks the same protocol (1), nothing stored changes, and person keys go to the relay in batches of at most 100.
