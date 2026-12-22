# 2026-12-22 · NXS-553 · A device of role owner or developer writes the origin, with the SDK's own write

- Decided by: coder on NXS-553
- Why: RFC 0012 has "a device of the person's account" write the origin. The store reads that as a member of kind device whose role record in the repository space reads `owner` or `developer`, which leaves out pm, role sessions, the migration member and apps. The store writes `spaceOrigin` with the SDK's own write, as for the kind marker, so `Opened::write` can refuse every other write of it with `WriteError::Origin`.
- Instead of: every member of kind device (an `app` device would write too); writing through `Opened::write` with an exception for the store's own step (any caller of the write path could then write it).
- Topics: spaces, sync, model
