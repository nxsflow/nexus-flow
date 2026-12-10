# 2026-12-10 · NXS-431 · The stuck-sync reopen also runs while the relay stopped a space the member left

- Decided by: coder on NXS-431
- Why: `nxs session end` leaves every space its member holds, so the relay answers `not_member` or `removed_member` for them, and the SDK reports that code as its last error while the connection goes on syncing the rest. The NXS-317 stop-gap reopened only a database with no error, so a session database that counted confirmed changes as unconfirmed (NXS-320) waited out its whole timeout and `end` refused with NotConfirmed; measured locally under load at 2 to 6 reds in 96, every one cleared by a reopen. Those two codes now count as a connection that still syncs; every other error still keeps the wait from reopening.
- Instead of: waiting longer in the test, which never helps since the count is never corrected on that open; reopening on any error, which would reopen databases whose relay refuses the connection.
- Topics: sync, sessions, nocentraldb
