# 2026-12-10 · NXS-422 · The report names the migration member's tag from its record

- Decided by: coder on NXS-422
- Why: RFC 0008 ("How the move runs", step 3) gives every migration member a free ticket tag, and the report's `tag` is that member's tag. The report took it from the keys of the tickets the run minted, so a run that minted none, such as the move of an empty v1 workspace, reported `"tag": null` although its member held a tag. It is a bug in the report, not a gap in the RFC: the report now reads the tag from the `spaceMember` record of the run's member, which stays when the member is removed. Every member of a run shares that tag, since a run carried on and a catch-up take it over, so it is the tag of the keys whenever the run minted any. A check, which creates no member, still reports `null`.
- Instead of: changing RFC 0008 to say the tag is `null` when the run mints no ticket, which would make the field mean two things and hide the tag the member did hold.
- Topics: migration
