# 2026-11-29 · NEX-270 · nxs ticket branch prints a record, its key as the other ticket commands show it

- Decided by: coder on NEX-270, on the owner's answer to NEX-269
- Why: the owner chose a record, `{key, branch}`, over a single JSON string (NEX-269), and `--md` still prints the bare name. The record's `key` is the key as `show` and `list` print it, with `~` and the first digits of the object id when two tickets hold one key, so a reader can pass it back to any ticket command and name that ticket; `branch` keeps the key as the ticket stores it, since git refuses a `~` in a branch name. `Engine::ticket_branch` returns both as a `TicketBranch`.
- Instead of: the key as stored in the record too, which names two tickets at once when they share it and is refused as `ambiguous_key` when passed back.
- Topics: tickets, output, json, v2
- Supersedes: 2026-11-29-NEX-123-nxs-ticket-branch-prints-the-name-as-a-json-string-and-alone-with-md.md
