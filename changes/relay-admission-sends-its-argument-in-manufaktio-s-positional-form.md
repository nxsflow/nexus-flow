---
type: fix
tickets: [NXS-506]
introduced: 0.701.0-alpha.15
---
The first sync of a new space on manufakt.io's relay gets its admission again: `nxs` sends the
admission call's argument in the form manufakt.io's backend reads.

## Symptom
The first `nxs sync` of a new space on manufakt.io's relay failed with `admission_failed`, and
the message said `relayApi.admission answered 400 InvalidRelayAdmissionInput`.

## When
Every first sync of a new space through manufakt.io's relay.

## Cause
`nxs` sent the call's argument as a JSON object, and manufakt.io's backend reads the JSON-RPC
`params` as the list of positional arguments, so it saw no identity.

## Fix
`nxs` sends the arguments of a backend call as that list: `relayApi.admission` sends
`"params":[{"identity":"…"}]`, and a call without arguments still sends no `params`.
