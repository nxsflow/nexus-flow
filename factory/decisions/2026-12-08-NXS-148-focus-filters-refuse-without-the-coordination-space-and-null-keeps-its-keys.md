# 2026-12-08 · NXS-148 · `--focus` and `--goal` refuse without the coordination space, and a `null` focus keeps its keys

- Decided by: pm
- Why: RFC 0005, "Ranking", left some shapes open.
  - `focus: null` leaves out only the ranking's focus key. Every JSON record has the same keys, so `focus` and `focus_goal` stay as `null`.
  - A repository that names no coordination space reads `focus: null`, the same as a reader that holds no copy.
  - `--focus` and `--goal` refuse with `no_coordination_space`, which RFC 0005 already lists. An empty list would read as "no work for the goals".
  - `--focus` sorts the tickets by goal position, keeping the `--sort` order within a goal.
  - `--goal` counts only current direct `serves` references, so it shows exactly what was written against the goal.
  Written into RFC 0005, "Ranking".
- Instead of: leaving out the JSON keys; an empty list for a reader without the space; `--goal` including inherited tickets.
- Topics: goals, focus, tickets, json
