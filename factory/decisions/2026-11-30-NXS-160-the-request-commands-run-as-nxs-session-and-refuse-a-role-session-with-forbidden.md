# 2026-11-30 · NXS-160 · The request commands run as NXS_SESSION, and refuse a role session with forbidden

- Decided by: coder on NXS-160
- Why: RFC 0009 has `nxs` refuse every request command from a role session but names no code. The `nxs request` commands run as the member a command runs as (RFC 0001, "Reading and writing"): the session `NXS_SESSION` names, otherwise the device, so a role session reaches the refusal at all. The store tells a role session by its session folder, which has no `agent` mark (only pm's has one, NEX-101), before it reads anything, since the session's database holds no coordination space. The refusal is v1's `forbidden`, which the member commands use for "this member may not do it" (NEX-99), with the session's role from its record when the repository space is held.
- Instead of: a new error code of its own, which the RFC does not name; or telling a role session by its role record alone, which a session not yet synced does not hold.
- Topics: requests, sessions, errors, cli, v2
