# 2026-12-01 · NXS-161 · A status entry holds the reason or the comment, and shares its instant with `statusAt`

- Decided by: coder on NXS-161
- Why: RFC 0009 has each transition write a thread entry "with the new status and the reason"; `accept` and `done` take an optional `--comment`, so its text is the entry's `body`, and the body is empty without one. A reason that is missing or blank is refused with `validation` before anything is read, as a blank comment is. The request's `status` and `statusAt` and the entry are written in one change, from one instant: `statusAt` to the second and the entry's `at` to the microsecond, as a ticket's `updatedAt` and its note's `createdAt` are. A status entry is not counted in `comments`. Each verb prints the request as `nxs request show` does, as `create` and `comment` do (NXS-160).
- Instead of: a separate `comment` entry beside the status entry for `--comment`, which would split one move into two entries.
- Topics: requests, store, output, v2
