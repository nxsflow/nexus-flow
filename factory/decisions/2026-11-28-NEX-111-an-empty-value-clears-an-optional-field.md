# 2026-11-28 · NEX-111 · An empty --set value clears an optional field, and a required one refuses it

- Decided by: coder on NEX-111
- Why: RFC 0002 gives `update` no way to unset a field, and v1 cleared `due`, `defer` and `assignee` with an empty value (`--set defer=`). v2 does so for every optional field: `design`, `completion_criterion`, `priority`, `due`, `defer_until`, `assignee` and `parent`, each written as NoCentralDB's clear. `type`, `title` and `description`, which `create` requires, refuse an empty or blank value with `validation`. A blank value that is not empty is kept as written in `design` and `completion_criterion`, and refused in every other field, as its value would be.
- Instead of: an `--unset` flag, which the RFC does not list; or clearing only v1's three fields, which would leave a parent or priority that cannot be taken back.
- Topics: tickets, nxs, v2
