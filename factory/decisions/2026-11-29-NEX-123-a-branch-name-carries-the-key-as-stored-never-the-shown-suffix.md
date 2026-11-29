# 2026-11-29 · NEX-123 · A branch name carries the key as stored, never the shown suffix

- Decided by: coder on NEX-123
- Why: a key two tickets hold is shown with `~` and the first digits of an object id, and git refuses `~` in a branch name. `nxs ticket branch` takes the ticket by key, shown key or object id, and its name begins with the key the ticket stores, as RFC 0002 forms it; a bare key two tickets hold is `ambiguous_key`, as in `show`.
- Instead of: the shown key with its suffix, which git refuses as a branch name.
- Topics: tickets, git, v2
