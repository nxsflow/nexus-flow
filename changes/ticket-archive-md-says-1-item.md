---
type: fix
tickets: [NXS-483]
introduced: 0.700.0-beta.1
---
`nxs ticket archive --md` and `nxs ticket unarchive --md` say "(1 item)" for one ticket.

## Symptom
`nxs ticket archive ka.4 --md` printed `archived ka.4 (1 items)`.

## When
The batch archived or unarchived exactly one ticket, and the output was Markdown.

## Cause
The Markdown line used the plural whatever the count.

## Fix
The line reads `(1 item)` for one ticket and `(<n> items)` for more.
