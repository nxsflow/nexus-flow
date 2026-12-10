---
type: feature
tickets: [NXS-419]
facade: breaking
---
`nxs migrate --check` on a moved workspace now lists each late redaction that the catch-up would write and that would hit a note already moved with its text. It also warns that the note's text stays in the change history.

## Problem
A late redaction that hits a note already moved with its text hides the note from every read, but the text stays in the change history of every member and at the relay. The catch-up said so. A `--check` before it only counted the late ops, so a user who checked first did not learn about the text until after the run.

## Use
Run `nxs migrate --check` before the catch-up. The report lists each such note in `reports` as `{ "kind": "redacted_in_history", "ticket": "<key>", "note": "<v1 note id>", "pending": true }`. It also prints a warning on stderr for each one, in every format: the pending redaction will hide the note from every read, but its text stays in the change history of every member and at the relay; rotate any secret it held. The catch-up's own entries have no `pending` key. On the seam, `MigrationReportEntry::RedactedInHistory` gains the field `pending: bool`, so a pattern that names its fields must now name `pending` too or end with `..`.
