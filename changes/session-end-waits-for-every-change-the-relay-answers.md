---
type: fix
tickets: [NXS-710]
introduced: 0.703.0-beta.3
facade: breaking
---
`nxs session end --discard-refused` waits until the relay has answered for every change, so it ends the session with the full list instead of refusing.

## Symptom
`nxs session end --discard-refused --yes` sometimes refused with "the session's database was not deleted: 1 unconfirmed, and still a member of 0 space(s)", and kept the session. A second try ended it.

## When
The session left several spaces, and its relay refused those writes one after another.

## Cause
The end stopped waiting as soon as the relay had refused the first change, while a later one was still unanswered.

## Fix
The end waits until the relay has answered every change, each confirmed or refused, and lists every change it drops in `dropped`. Without `--timeout` it waits until the relay has answered every change, however long that takes. A relay that does not answer ends the wait after `--timeout`, and the session is kept; when the relay refused changes before that, the refusal says how many, and a plain `nxs session end` adds that `--discard-refused` drops them once the rest is confirmed or refused. Library embedders: `SessionError::NotConfirmed` carries the new fields `refused`, the number of refused changes, and `dropping_refused`, whether the end was `session_end_dropping_refused`.
