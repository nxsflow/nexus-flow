# 2026-11-29 · NEX-274 · `nxs goal add` prints the goal as `nxs goal show` does

- Decided by: Carsten
- Why: RFC 0005 did not say what `nxs goal add` prints, and v1 had no goals. It prints the new goal as `nxs goal show` prints it, as `nxs ticket create` prints what `nxs ticket show` prints, so an agent reads one shape. RFC 0005, "Public surfaces this RFC brings", says so.
- Instead of: (b) the goal as one row of `nxs goal list`.
- Topics: goals, json, cli, v2
