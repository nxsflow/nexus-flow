# 2026-11-30 · NXS-147 · show --md prints a goal reference with its goal status, and not current when it is not

- Decided by: pm, on NXS-147
- Why: `show --md` lists a reference as `- <kind> <label> (<state>)` (NXS-116), which hid what RFC 0005 adds to a reference to a goal. A goal reference now reads `- serves <label> (<state>, <goal_status>)`, with `, not current` appended inside the parentheses when `current` is false; without a goal status, for a reader who cannot resolve the goal, the status is left out, as in `(not_accessible, not current)`. A `cites` reference reads as before.
- Instead of: leaving `show --md` at NXS-116's layout, which shows neither the goal's status nor that a goal belongs to a coordination space the repository left.
- Topics: goals, references, tickets, nxs, v2
