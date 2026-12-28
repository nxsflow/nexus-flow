# 2026-12-28 · NXS-463 · pm keeps the session grants it confirms in its own folder, by member

- Decided by: coder on NXS-463
- Why: CEN-123's revoke takes pm's own bearer and answers 0 for another pm's `session_id`, and every session grant ends with the pm grant it came from, so only the pm that confirmed a grant can use its id. `nxs sign-in --confirm <user_code> --member <member>` therefore keeps the id in `sessions/<pm>/role-sessions.toml` (member id → `session_id`, readable by pm's user alone, written under `sign-in.lock`), which dies with pm's session. The confirmation's answer names no member, so `--member` says which one; without it nothing is kept, and the output's `member` is `null`. `nxs member remove`, run as that pm, revokes the kept id after the removal and forgets it once the broker took it.
- Instead of: a `sessionId` field on the role session's `spaceMember` record, which needs a model version and gives the id to members that cannot use it; matching the confirmation's `session_name` against the records, which role sessions do not carry and which need not be unique.
- Topics: manufaktio, sessions, members
