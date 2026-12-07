---
type: fix
tickets: [6j6v.nmn6]
introduced: 0.224.0
facade: none
---
Opening a workspace database that has only just been created no longer fails with `failed to set sqlite pragmas: database is locked`.

## Symptom
The open failed with `failed to set sqlite pragmas: database is locked`.

## When
Another connection was writing to the new database at that moment, for example when two `nxf`, `nxm` or `nxc` processes start together on a new workspace, or a watching app re-opens a database that was deleted and recreated.

## Cause
The switch to WAL mode gave up at once when the database was busy.

## Fix
The switch to WAL mode now tries again for up to 5 seconds instead of giving up at once.
