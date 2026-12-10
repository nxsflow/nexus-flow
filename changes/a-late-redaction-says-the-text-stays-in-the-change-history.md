---
type: feature
tickets: [NXS-378]
facade: breaking
---
`nxs migrate` now says plainly, when a late redaction hides a note that already moved with its text, that the text stays in the change history and that a secret in it must be rotated.

## Problem
A redaction that reaches the space after its note moved hides the text from every read: the note, its body and its migration records. But the change that moved the note is signed and immutable, so the text stays in the change history of every member and at the relay. The move did not say so, and a user could take the redaction for an erasure.

## Use
Run `nxs migrate` as before. The report lists each such note in `reports` as `{ "kind": "redacted_in_history", "ticket": "<key>", "note": "<v1 note id>" }`, and `nxs migrate` prints a warning on stderr for it, in every format: the text is hidden from every read, but stays in the change history of every member and at the relay; rotate any secret it held. The run keeps the entry in its stored report, so `nxs migrate --check` lists it again. On the seam, `MigrationReportEntry` has the new variant `RedactedInHistory { ticket, note }`, which an exhaustive `match` must now handle.
