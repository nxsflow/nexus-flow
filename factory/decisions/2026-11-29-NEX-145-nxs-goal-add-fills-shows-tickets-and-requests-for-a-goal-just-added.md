# 2026-11-29 · NEX-145 · nxs goal add fills show's tickets and requests for a goal just added

- Decided by: Carsten (NEX-274) that `nxs goal add` prints the goal as `nxs goal show` does; coder on NEX-145 for how a goal just added fills that record
- Why: RFC 0005, "Public surfaces this RFC brings", says `nxs goal add` prints the new goal as `nxs goal show` prints it (NEX-274). No ticket can serve a goal before it exists, so `tickets` is `[]`, or `null` without a repository space, and `requests` is `[]` until requests exist (RFC 0009). `Engine::goal_add` returns the store's `Goal`, whose `tickets` is the count of `nxs goal list`; the CLI turns it into show's list.
- Instead of: reading the tickets and requests that serve the goal after writing it, a read that finds nothing for a goal just added.
- Topics: goals, cli, output, v2
