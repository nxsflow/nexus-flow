---
type: fix
tickets: [NXS-475]
introduced: 0.700.0-beta.1
---
`nxs session end` no longer deletes a session's database and keys while its relay refused some of its writes, which then existed only in that database.

## Symptom
`nxs session end` printed the session as ended and deleted its database and keys, although no other member ever received what the session wrote.

## When
The session's relay refused its pushes, such as a relay that refuses every new space or one that never knew the session's spaces.

## Cause
The SDK stops counting a change as unconfirmed once the relay refuses it, and `nxs session end` deleted the database once nothing was unconfirmed.

## Fix
`nxs session end` checks the changes the relay refused, in all and per space, before it deletes anything. When there are any, it keeps the session and fails with the error kind `refused`, naming each space, how many of its changes were refused and the relay's code. The database and keys are deleted through the SDK's delete-database call, which itself refuses while changes no relay confirmed remain; `nxs session end` then fails with the error kind `conflict` and keeps them.
