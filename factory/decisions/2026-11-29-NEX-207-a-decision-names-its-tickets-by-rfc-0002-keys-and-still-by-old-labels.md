# 2026-11-29 · NEX-207 · A decision names its tickets by RFC 0002 keys, and still by old labels

- Decided by: Carsten
- Why: RFC 0003 accepted "a ticket id or a range, as today" on a decision, while RFC 0002's keys are `ka.42` with ranges `ka.13..ka.23`. `nxs decision add --ticket` accepts RFC 0002 keys and ranges, and keeps accepting `NEX-…` labels as plain text for decisions moved from v1 or from Linear; a handle uses the key as written, with its `.` kept (`2026-12-01-ka.42-slug`). Old decisions keep their links, and new ones use the new keys. RFC 0003 says so.
- Instead of: (b) RFC 0002 keys only, with moved decisions keeping their old labels as text in the body.
- Topics: decisions, tickets, v2
