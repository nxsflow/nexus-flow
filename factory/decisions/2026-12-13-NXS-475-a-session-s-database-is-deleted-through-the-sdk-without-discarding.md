# 2026-12-13 · NXS-475 · A session's database is deleted through the SDK, without discarding

- Decided by: coder on NXS-475
- Why: `nxs session end` deletes the database and its key file with `nocentraldb::delete_database_with`, `discard_unconfirmed` false, and then removes the session's folder. The SDK then refuses with `invalidValue` while changes no relay confirmed remain, whatever nexus-flow's own checks found. The SDK refuses a database still open in this process with the same code, and a dropped handle can still be closing while its sync stops (NXS-431), so the delete retries an `invalidValue` every 100 ms for up to 2 s; a refusal that remains fails `end` and nothing is deleted.
- Instead of: `fs::remove_dir_all` on the folder, which deletes whatever the database holds; or matching the SDK's message text to tell an open database from unconfirmed changes.
- Topics: sessions, storage, store
