# 2026-12-16 · NXS-539 · Each refresh of a bound sign-in moves signed_in_until in member.toml

- Decided by: coder on NXS-539
- Why: RFC 0012 has `signed_in_until` read the end of the longer grant, and central-infra's broker (CEN-99) gives a bound refresh token 7 days, renewed by each refresh up to 30 days after the confirmation, without returning that end. `nxs sign-in --device --wait` records 7 days after the confirmation, and each refresh of a bound sign-in, under the lock on `sign-in.lock`, writes `min(refresh + 7 days, confirmation + 30 days)` into the session's `member.toml` while its `[manufaktio]` table names that stage, so pm asks the person a day before the end that holds. The write is best effort: it is `nxs`'s estimate, and a failed write keeps the earlier, sooner end. A sign-in made before keys existed keeps the end it recorded.
- Instead of: 30 days after the confirmation from the start, which overstates a grant that lapses after 7 days of no use; leaving 7 days after the confirmation, which would have pm ask the person every 6 days though the grant runs on.
- Topics: manufaktio, sessions, sync
