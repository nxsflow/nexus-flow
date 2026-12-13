# 2026-12-12 · NXS-286 · Session and device commands print the member's own id, and the device commands still print the text the next command takes

- Decided by: coder on NXS-286
- Why: NoCentralDB 0.2.0-beta.2 meets R16 (`Db::member()`, `Invitation::member()`), so the `null` both stop-gaps waited on is gone: `nxs session start`, `complete-pairing` and `invitation` print `member`, and `nxs device join` and `nxs device pair` print `member_id`, always the id `nxs member add` shows; the three device commands keep chaining by the text the next one takes, as the owner decided on NXS-275.
- Instead of: keeping `member` and `member_id` optional in the seam, which leaves a `None` no caller can get any more.
- Topics: sessions, members, nocentraldb, cli, v2
- Supersedes: 2026-11-29-NEX-259-nxs-session-start-prints-member-null-until-nocentraldb-gives-a-sub-agent-its-id.md, 2026-11-30-NXS-275-nxs-device-join-and-pair-print-the-text-the-next-command-takes.md
