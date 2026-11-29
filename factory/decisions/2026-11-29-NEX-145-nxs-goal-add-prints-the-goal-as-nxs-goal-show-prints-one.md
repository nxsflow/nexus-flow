# 2026-11-29 · NEX-145 · nxs goal add prints the goal as nxs goal show prints one

- Decided by: coder on NEX-145; provisional until pm or the owner says otherwise
- Why: RFC 0005 names a goal's JSON in `nxs goal list` and `show`, but not what `add` prints. `nxs ticket create` prints the ticket as `show` does, so `add` prints the goal with show's keys: list's keys with `description` after `title`, `tickets` as a list, `[]` for a goal just added and `null` without a repository space, and `requests` `[]` until requests exist. `Engine::goal_add` returns the store's `Goal`, whose `tickets` is the count.
- Instead of: list's keys alone, which leave out the description the command was given; or the key alone, which an agent would have to read back.
- Topics: goals, cli, output, v2
