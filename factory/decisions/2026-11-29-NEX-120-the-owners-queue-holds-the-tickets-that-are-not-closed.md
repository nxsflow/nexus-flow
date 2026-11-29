# 2026-11-29 · NEX-120 · The owner's queue holds the tickets that are not closed

- Decided by: coder on NEX-120
- Why: RFC 0002, "Questions to the owner", makes the owner's queue "every open ticket of type `question`, and every open ticket assigned to the owner's account", with "open" in plain type, not the status `open`. `list --owner` reads it as not closed, so a question or task the owner has started, `in_progress`, stays in the queue until it is closed. The owner's account is the account of every member whose `spaceMember` record holds the role `owner`, and a ticket is held by it when its `assignee` is `account:` and that fingerprint. Archived tickets are left out, as everywhere in `list`. `--owner` combines with the other filters, so `--owner --status open` gives the status `open` alone.
- Instead of: the status `open` alone, which drops a started owner task from the queue while the owner still holds it.
- Topics: tickets, owner, v2
