# 2026-11-30 · NXS-277 · Session and device commands print the member id the SDK gives

- Decided by: coder on NXS-277, as NEX-259 planned once R16 landed
- Why: NoCentralDB 0.2.0-beta.2 brings `Db::member()` and `Invitation::member()` (R16), so `nxs session start`, `complete-pairing` and `nxs device join` read the id from the member's database, and `nxs device pair` from the new device's invitation; `member` and `member_id` are never `null`, and the store holds them as `String`, not `Option`.
- Instead of: keeping `null` until the session's first sync; reading `nxs device pair`'s id from a space it added the device to, which is `null` when it added it to none.
- Topics: nocentraldb, sessions, members, stop-gap
- Supersedes: 2026-11-29-NEX-259-nxs-session-start-prints-member-null-until-nocentraldb-gives-a-sub-agent-its-id.md
