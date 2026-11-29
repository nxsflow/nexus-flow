# 2026-11-28 · NEX-119 · A defer date alone is its first second in UTC

- Decided by: coder on NEX-119
- Why: `deferUntil` is stored as written, an RFC 3339 date or date-time (NEX-110). `deferred(now)` compares it with now in whole seconds after the epoch: a date-time with its offset applied and its fraction dropped, a date alone as 00:00:00 UTC of that day. The rule is the same on every machine, whatever its time zone.
- Instead of: a date as midnight in the reader's local time zone, which makes two readers disagree on whether a ticket is deferred.
- Topics: tickets, derived-state, v2
