---
type: fix
tickets: [NXS-431]
introduced: cycle
---
`nxs session end` no longer keeps a session's database and keys because changes the relay had already confirmed were still counted as unconfirmed.

## Symptom
`nxs session end` refused with "its relay did not confirm … unconfirmed change(s) before the timeout", while the relay connection was `connected`.

## When
Rarely, when another command of the same session had written just before, and its push was answered while `nxs session end` opened the session's database.

## Cause
The database kept counting the changes the other command had already confirmed. The wait opens the database again in that case, but not once the relay had stopped the spaces the session just left, which every `nxs session end` does.

## Fix
The wait also opens the database again while the relay has stopped only spaces the member left, and the session then ends.
