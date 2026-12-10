---
type: fix
tickets: [NXS-228, NXS-294]
introduced: cycle
---
`nxs sync` no longer reports a sync as done when the relay refused the space; it fails with the error kind `refused`.

## Symptom
`nxs sync` reported a sync as done for a space that never left the device.

## When
The relay refused the space, as a relay does that does not allow the space's creator.

## Cause
NoCentralDB 0.2.0-beta.2 no longer counts a refused change as unconfirmed, so `nxs sync` finished and recorded the sync.

## Fix
`nxs sync` fails with the error kind `refused`, naming the space and the relay's code, such as `not_allowed`; the space stays on the device. `nxs sync --status` lists such spaces in a new field, `refused`.
