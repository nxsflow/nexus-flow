# 2026-12-09 · NXS-392 · A decision file RFC 0003 would not take stops the move with decision_file_invalid

- Decided by: Carsten (on NXS-392, 2026-12-09)
- Why: a decision file with no heading, a missing field or a title over 200 characters stops the move with the public code `decision_file_invalid`. The message names the file's path and the rule it breaks, never its contents. The files before it stay moved and the run stays in `replaying`; once the team fixes the file on the base branch, `nxs migrate` carries the run on (RFC 0008, "The decision files").
- Instead of: skipping the file and reporting it, which would let a decision go missing unnoticed; reusing `v1_unreadable`, which is about the v1 workspace and changes nothing.
- Topics: migration
