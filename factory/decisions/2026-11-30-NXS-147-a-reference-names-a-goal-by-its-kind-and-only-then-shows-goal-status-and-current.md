# 2026-11-30 · NXS-147 · A reference names a goal by its kind, and only then shows goal_status and current

- Decided by: coder on NXS-147
- Why: RFC 0005 says each reference "whose target is a goal" gains `goal_status` and `current`, but a reader that cannot resolve the target cannot tell its collection. The kind can: `serves` and `proposed` name a goal, `cites` a ticket. So a `serves` or `proposed` reference always carries both keys, `goal_status: null` when the reader does not hold the goal, and a `cites` reference carries neither. `current` compares the target's space with the coordination space `nexus-flow.toml` names, whether or not the database holds it, and is `false` when the file names none.
- Instead of: deciding by the resolved target's collection, which would drop both keys exactly for the role session that sees the goal as `not_accessible`; or printing `goal_status` and `current` as `null` on every `cites` reference.
- Topics: goals, references, tickets, json, v2
