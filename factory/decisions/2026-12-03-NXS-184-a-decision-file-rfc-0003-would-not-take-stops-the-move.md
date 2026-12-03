# 2026-12-03 · NXS-184 · A decision file RFC 0003 would not take stops the move

- Decided by: coder on NXS-184
- Why: a file without a heading, a required field or a topic, or with a title longer than 200 characters, stops the move with `Invalid`, its path and the rule it breaks, and nothing of it is written; the files before it stay moved and a second run carries on from it. `cargo xtask decisions --check` keeps such files off the base branch, so the case is for other repositories. Which error code `nxs migrate` gives it is left to the ticket that wires the command, since RFC 0008 names none.
- Instead of: skipping the file with a report RFC 0008 does not name; or writing a decision with empty fields.
- Topics: migration, decisions
