---
type: feature
tickets: [NXS-396]
facade: breaking
---
`nxs migrate --undo` lists the tickets someone changed in v2 after the move, and a refusal with
`verification_failed` prints the run's whole report, its mismatches included.

## Problem
Undoing a move deletes the moved tickets, so work done on them in v2 stays only in the deleted
tickets, and the undo did not say which tickets that was. A move whose verifying found
differences between v1 and the space refused with `verification_failed` and only the number of
mismatches, so the team could not see what differed without reading the space by hand.

## Use
The report of `nxs migrate --undo` lists each deleted ticket that a member other than the
migration member changed, as `{ "kind": "changed_after_move", "ticket": "mg.4", "v1": "6j6v.0042",
"members": ["…"] }`; only an undo lists them. When `nxs migrate` or `nxs migrate --check`
refuses with `verification_failed`, it prints `{"error": {"kind": "verification_failed", "msg":
"…"}, "report": {…}}` with exit code 1: the run's report in state `verification_failed`, with
each mismatch as `{kind, item, field, v1, v2}` and the run's own reports, such as its dropped
fields. With `--md`, the mismatches follow the error on stderr as a table. At the library seam,
`MigrateError::report()` returns that report for the error in `Error::Migrate`, which is the new
variant `MigrateError::VerificationFailed`; `MigrationReportEntry` gains `ChangedAfterMove`,
`MigrationReportState` gains `VerificationFailed`, and `MigrationMismatch` names the type of a
report's mismatches, so code that matches these enums exhaustively has to handle the new
variants.
