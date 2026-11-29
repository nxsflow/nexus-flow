# 2026-11-29 · NEX-100 · session end refuses while its member holds a space or has unconfirmed writes

- Decided by: pm, on coder's recommendation; provisional until the owner approves the PR
- Why: RFC 0001 has `nxs session end` remove the session's own member, wait for sync and delete its database. A session's member has no relay setting yet (NEX-230), so nothing it writes can leave, its removal included. `end` therefore deletes the session's folder only when nothing would be lost: no unconfirmed write and no space it holds. Otherwise it refuses with the error kind `conflict`, says how many changes are unconfirmed and how many spaces it holds, and deletes nothing. NEX-230 brings the leaving (`Space::leave`) and the wait with `--timeout`, and then this refusal applies only once the wait has timed out.
- Instead of: leaving the spaces and deleting at once, which loses every write no relay has taken; or leaving and then refusing, which writes a removal that can never leave either.
- Topics: sessions, sync, store, errors
