# 2026-11-29 · NEX-120 · The owner's queue holds the tickets whose status is open

- Decided by: Carsten (NEX-256: take v1 nxf's behaviour)
- Why: RFC 0002, "Questions to the owner", makes the owner's queue "every open ticket of type `question`, and every open ticket assigned to the owner's account". v1 has no `--owner`; its `list --status open` keeps the items whose status is exactly `open` (`crates/facade/src/read.rs`, `list_selected`), so `list --owner` reads "open" the same way: a question or task the owner has started, `in_progress`, is not in the queue. The owner's account is the account of every member whose `spaceMember` record holds the role `owner`, and a ticket is held by it when its `assignee` is `account:` and that fingerprint. Archived tickets are left out, as everywhere in `list`. `--owner` combines with the other filters.
- Instead of: "open" as not closed, which kept started owner tickets in the queue.
- Topics: tickets, owner, v2
