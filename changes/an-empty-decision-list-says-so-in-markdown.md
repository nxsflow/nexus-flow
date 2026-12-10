---
type: fix
tickets: [NXS-292]
introduced: cycle
---
`nxs decision list --md` no longer prints nothing when the list is empty.

## Symptom
`nxs decision list --md` printed nothing.

## When
No decision was recorded, or none matched the filters.

## Cause
The Markdown form printed one line per decision and nothing else, so an empty list gave empty output.

## Fix
It says that no decisions are recorded, or, with a filter, that no decision matches the filters.
