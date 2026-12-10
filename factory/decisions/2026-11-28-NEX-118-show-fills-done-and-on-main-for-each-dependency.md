# 2026-11-28 · NEX-118 · show fills done and on main for each dependency

- Decided by: coder on NEX-118
- Why: RFC 0002 gives `deps` and `dependents` as `{key, status, done, on_main}`. Once a ticket's `done` and `on_main` are derived, `show` derives them for each dependency it lists with the same rule and the same read of the base branch, so a reader sees which dependency still blocks without a second `show`. `dependents` stays empty until the reverse edges land (NEX-119). The base branch's titles are read once per `show`, and only when a value needs them.
- Instead of: leaving the dependencies' values `null` until readiness lands, which shows a merged dependency as not known beside a ticket that is known.
- Topics: tickets, derived-state, v2
