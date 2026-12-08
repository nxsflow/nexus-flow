---
type: feature
tickets: [NXS-182]
---
The move from v1 carries every note to its ticket, with its v1 author and time, and keeps the text of a note redacted in v1 out of the space.

## Problem
The move from v1 did not carry v1's notes, nor say what of v1 has no place in v2.

## Use
The move carries each note to its ticket, with its v1 author and time. A note that was redacted in v1 arrives deleted and empty: its text is not copied into the space, and its migration records keep the op's signature but not its content. Custom fields, list fields, chunks and links to chat threads have no place in v2 and stay only in their ops' migration records. The move lists each ticket that held a custom field or a list field, with the field and its last value.
