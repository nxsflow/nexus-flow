# 2026-12-05 · NXS-331 · The ticket screens cut an author's fingerprint to eight characters, show a blocked or deferred ticket as such, and give a status sign only where the record has the status

- Decided by: coder on NXS-331
- Why: a note's author is a 64-character account fingerprint, which nobody types, so `show` prints its first eight characters and `-v` the whole of it (F3). An open ticket that is blocked or deferred shows `✗ blocked` or `◌ deferred` in `list`, `show` and the footer's count, since that is what a person acts on. `show` gives a dependency and a dependent its status sign, which the record carries, but children and the replacing ticket only their keys, since the record holds no status for them and the screen makes no second read
- Instead of: the whole fingerprint everywhere, the stored status `open` for a blocked ticket, or reading each related ticket again for its status
- Topics: cli-output, nxs
