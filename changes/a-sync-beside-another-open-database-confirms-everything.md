---
type: fix
tickets: [NXS-317]
introduced: cycle
facade: none
---
`nxs sync` no longer times out with changes counted as unconfirmed that the relay has already confirmed.

## Symptom
`nxs sync` timed out and reported changes as unconfirmed.

## When
Another command still had the same database open, and its push was answered while `nxs sync` opened it.

## Cause
The database kept counting the changes the other connection had already confirmed.

## Fix
`nxs sync` opens the database again once it has stayed connected with nothing behind and the same changes unconfirmed for two seconds, and then finishes.
