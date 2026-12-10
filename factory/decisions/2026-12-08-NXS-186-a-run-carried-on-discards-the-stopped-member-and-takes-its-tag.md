# 2026-12-08 · NXS-186 · A run carried on discards the stopped member and takes its tag

- Decided by: coder on NXS-186
- Why: RFC 0008 says a run carried on adds a new migration member, since the old one went with its process; but a killed run leaves that member in the space and its folder on disk, holding changes the device may never have received. The device removes it from the space if it is still a member, deletes its folder (found by opening each folder under `<data dir>/migration/` and comparing the member id; a folder another process holds open is left alone), and adds the new member with the old member's tag, which is then free. Unsynced changes in the deleted folder are discarded; the run replays those ops again from `last`, so nothing is lost. Keys continue the old member's numbering, so a carried-on run mints the same keys as an uninterrupted one. The run's `member` field is set to the new member.
- Instead of: leaving the stopped member in the space with a writer role and its folder on disk, where its unsynced changes could one day reach the space a second time; or a new tag, after which the keys of one run switch tag half way.
- Topics: migration, members
