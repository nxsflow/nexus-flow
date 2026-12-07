---
type: fix
tickets: [NXS-287]
introduced: cycle
---
`nxs decision add --help` now says when `--decided-by` is required, and the refusal tells the writer to pass `--decided-by`.

## Symptom
`nxs decision add` without `--decided-by` was refused with a message asking to name who decided, and `--help` said only that the writer's role from its role record is used when the flag is left out.

## When
The writer's role record says owner, or the writer has none, and `--decided-by` is left out.

## Cause
The help text and the refusal did not name the case or the flag.

## Fix
`nxs decision add --help` says that a writer whose role record says owner, or that has none, must give `--decided-by`, and the refusal tells it to pass `--decided-by`.
