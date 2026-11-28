# 2026-11-28 · NEX-246 · A member with a freed tag needs a sync only until it has created a key with it

- Decided by: Carsten
- Why: RFC 0002 has a member that takes over a freed tag wait for its first sync before it creates a ticket, but NoCentralDB 0.1.0-beta.1 reports `initial_sync_complete` only for the current open, and nothing recorded that a copy had synced once. A member's own first key with the tag was created after a full sync, so its copy already holds every key the earlier holders created, and keys are never deleted. So no new record is stored: the member needs a completed sync in the current open only until its copy holds a key it created itself with that tag, and creates tickets offline after that. RFC 0002, "Ticket ids", says so.
- Instead of: (b) a per-space sync record, a new stored format; (c) a completed sync in every open before minting with a freed tag, which never lets such a member create a ticket offline.
- Topics: tickets, members, sync, v2
