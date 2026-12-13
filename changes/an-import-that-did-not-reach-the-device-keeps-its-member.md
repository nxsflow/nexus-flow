---
type: fix
tickets: [NXS-478]
introduced: cycle
---
`nxs migrate --from-linear` no longer deletes its import member's database when the device did not receive what the member wrote, and a migration member's database is deleted only once no change in it is unconfirmed.

## Symptom
An import that timed out waiting for the device to receive its tickets deleted the import member's database, the only copy of what it had written, before it reported the timeout.

## When
The device did not hold every imported ticket as the import member wrote it before the import's wait ran out.

## Cause
The import removed its member and deleted its folder before it returned the failed wait, and a migration member's folder was deleted as a whole, whatever its database held.

## Fix
An import that times out keeps its member and the member's database, and the next `nxs migrate --from-linear` of the same team discards it and writes what the device misses. A migration member's database is now deleted through NoCentralDB, which refuses while it holds changes no relay confirmed; the folder is then kept.
