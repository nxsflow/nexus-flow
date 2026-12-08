# 2026-12-08 · NXS-152 · The health rule takes plain ticket facts and counts a period with both ends

- Decided by: coder on NXS-152
- Why: RFC 0007's health rule is pure, so `status::health::health` takes the ids of the goals in focus in their order (or none without a coordination space) and one `HealthTicket` per ticket: its status, resolution, derived `ready`, `blocked` and `flags`, `due`, `closedAt`, whether it is archived, whether it waits for the owner, and the id of the goal it ranks by; the reader that fills them (NXS-154) owns the reads. `done_in_period` counts a close from `since` up to `until`, both included, as the RFC's words read; `overdue` counts a `due` strictly before `until`. `ready` and `blocked` are counted as RFC 0002 derives them. Times are compared as RFC 3339 strings in UTC, as `nxs` writes them, which needs no new dependency.
- Instead of: taking the full `Ticket`, which ties the rule to every field of the ticket read and makes the table test build tickets field by field; a half-open period, which the RFC does not say; or a time-parsing dependency for strings `nxs` already writes in one form.
- Topics: status, health, goals, v2
