---
type: fix
tickets: [NXS-422]
introduced: cycle
---
`nxs migrate` now names the migration member's ticket tag in its report even when the run moved no ticket.

## Symptom
The report of a complete move showed `"tag": null`.

## When
The v1 workspace held no item, so the run minted no ticket key, such as the move of an empty workspace.

## Cause
The report took the tag from the keys of the tickets the run wrote, instead of from the migration member that holds it.

## Fix
The report reads the tag from the migration member's `spaceMember` record, which every run's member has.
