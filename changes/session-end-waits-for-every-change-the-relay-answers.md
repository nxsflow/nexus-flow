---
type: fix
tickets: [NXS-710]
introduced: 0.703.0-beta.3
---
`nxs session end --discard-refused` no longer refuses a session whose relay refused every change, as if one were still unconfirmed.

## Symptom
`nxs session end --discard-refused --yes` refused with "the session's database was not deleted: 1 unconfirmed, and still a member of 0 space(s)", and kept the session.

## When
The session left several spaces, and its relay refused those writes one after another rather than all at once.

## Cause
The end stopped waiting on the relay as soon as it had refused the first change, while a later one had not been answered yet.

## Fix
The end waits until the relay has answered every change, each confirmed or refused. It then ends the session and lists each refused change in `dropped`. A relay that does not answer still ends the wait after `--timeout`, and the session is kept.
