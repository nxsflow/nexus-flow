# 2026-11-29 · NEX-259 · `nxs session start` prints `member: null` until NoCentralDB gives a sub-agent its own id

- Decided by: Carsten
- Why: RFC 0001 has `nxs session start` print `member`, but NoCentralDB 0.1.0-beta.1 tells a starting sub-agent no member id before an admin adds it: `Db` has no member-id accessor, and `Invitation` exposes only `fingerprint()`. Nobody needs the id at start, because pm adds a session by its invitation and learns the id from `nxs member add`, and the session learns it after its first sync. So `member` is `null` until then, and pm asks NoCentralDB for an accessor (R16). The stop-gap is named temporary in RFC 0001 and has a ticket to remove it.
- Instead of: (b) computing the id from the invitation's bytes, which re-implements an SDK internal and breaks silently when the pin moves.
- Topics: sessions, members, nocentraldb, v2
