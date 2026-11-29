# 2026-11-29 · NEX-120 · List reads every ticket through byUpdatedAt and drops the archived ones in memory until NEX-233

- Decided by: coder on NEX-120, as pm asked on the ticket on 2026-11-29
- Why: RFC 0002, "Indexes", reads the unarchived tickets through `byStatus` and `byType` with `archivedAt` unset in the equality prefix, and the Rust SDK at 0.1.0-beta.1 refuses an unset value in `Query::equal` (NEX-233). `tickets::list` reads every ticket of the space through `byUpdatedAt`, which fixes nothing, and drops the deleted and archived ones in memory; the status, type, epic and assignee filters are walks over what it read, as the label filter is until R14. This is provisional: the test `the_sdk_cannot_yet_select_unarchived_tickets_by_archived_at_unset` in `crates/store/tests/model_tickets.rs` fails once the SDK can select an unset field, and `tickets::list` then reads through `byStatus` and `byType`. The answers do not change with the switch, only the cost of a read.
- Instead of: waiting for NEX-233, which blocks the path to the first local v2 test (NEX-250); or pinning `archivedAt` to a value, which no unarchived ticket holds.
- Topics: tickets, indexes, nocentraldb, v2
