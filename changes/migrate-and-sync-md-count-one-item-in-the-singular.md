---
type: fix
tickets: [NXS-485]
introduced: 0.700.0-beta.1
---
`nxs migrate --md`, `nxs migrate --from-linear --md` and `nxs sync --md` say "1 note", "1 issue" or "1 change" for one item.

## Symptom
`nxs migrate --md` printed lines such as `2 tickets, 1 notes, 1 memories, 1 decision files`, `nxs migrate --from-linear --md` printed `1 issues` and `1 tickets to create`, and `nxs sync --md` printed `the relay refused 1 changes; they stay on this device`.

## When
A count in the Markdown report was exactly one.

## Cause
The Markdown lines used the plural whatever the count.

## Fix
Each count reads in the singular for one and in the plural otherwise, and `nxs sync --md` says a single refused change "stays on this device".
