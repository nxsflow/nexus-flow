---
type: fix
tickets: [NXS-710]
introduced: 0.703.0-beta.3
---
`nxs session end --discard-refused` waits until the relay has answered for every change, so it ends the session with the full list instead of refusing.

## Symptom
`nxs session end --discard-refused --yes` sometimes refused with "the session's database was not deleted: 1 unconfirmed, and still a member of 0 space(s)", and kept the session. A second try ended it.

## When
The session left several spaces, and its relay refused those writes one after another.

## Cause
The end stopped waiting as soon as the relay had refused the first change, while a later one was still unanswered.

## Fix
The end waits until the relay has answered every change, each confirmed or refused, and lists every change it drops in `dropped`. A relay that does not answer ends the wait after `--timeout`, and the session is kept.
