# 2026-11-29 · NEX-265 · `complete-pairing` prints `{session, member, invitation}`, and pm keeps an `agent` mark

- Decided by: Carsten
- Why: RFC 0001 gave `nxs session complete-pairing` no JSON, and step 4 of "Starting pm" needs pm's certified invitation, which only the completed database can print. The command prints the same shape as `nxs session start`, `{session, member, invitation}`, with `member` `null` until R16. NoCentralDB 0.1.0-beta.1 takes a member's kind only from the options a database is opened with, so pm's session folder holds an empty mark `agent`, and pm always reopens as an agent. RFC 0001, "Starting pm" and "The local data on disk", says so.
- Instead of: the shape of `nxs device join` plus the invitation; keeping RFC 0001's layout and asking NoCentralDB for an accessor that gives a database's own kind.
- Topics: sessions, members, pairing, v2
