# 2026-12-03 · NXS-184 · A moved file finds the decision it supersedes by handle and title

- Decided by: coder on NXS-184
- Why: a moved memory's handle is `<date>-no-ticket-<key>`, which a decision file of the same day and slug shares, and handles are not unique (RFC 0003, "Handles"). The superseded file is in the folder, so the move knows its title and links the decision of that handle and title, moved in this run or an earlier one.
- Instead of: the handle alone, which can link a moved memory; or a link from the file's migration record to its decision, which the record's fields do not hold.
- Topics: migration, decisions
