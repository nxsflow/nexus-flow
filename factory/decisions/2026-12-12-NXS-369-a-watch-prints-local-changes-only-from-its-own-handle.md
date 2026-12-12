# 2026-12-12 · NXS-369 · A watch prints local changes only from writes through its own handle

- Decided by: Carsten (option (a))
- Why: NoCentralDB's change feed is fed only by writes through its own handle, confirmed by NoCentralDB for 0.5.0-beta.2. `nxs request watch` prints `local` lines for writes through its own handle, in its own process, and remote changes from other members and devices; a write the same member makes through another process shows in the snapshot at the next start. Waking a pm on another repository's change and keeping role sessions' copies fresh are remote changes and are unaffected. Written into RFC 0009, "Learning of a request".
- Instead of: asking NoCentralDB for change events across the handles of one database, an owner decision on their SDK API that nothing in nexus-flow needs today; to revisit if a desktop app and the CLI share one device database.
- Topics: requests
