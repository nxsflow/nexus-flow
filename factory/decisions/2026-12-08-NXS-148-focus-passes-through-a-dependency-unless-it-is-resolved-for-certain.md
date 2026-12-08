# 2026-12-08 · NXS-148 · Focus passes through a dependency unless it is resolved for certain

- Decided by: coder on NXS-148
- Why: RFC 0005 passes focus on to "an unresolved dependency" of a ticket in focus, and readiness reads a dependency closed as `done` as resolved only once it is on main, which a reader without a checkout does not know (`resolved` is `null`). The walk treats such a dependency as unresolved, so it and what it depends on keep the goal's focus, as readiness keeps the dependent from being ready. The walk takes the goals in their order and reaches, from the tickets that serve each, every ticket no earlier goal reached, through children and unresolved dependencies, so each ticket gets the first goal that reaches it and a cycle ends the walk. A dependency or epic the local copy does not hold, or that is deleted, is not walked.
- Instead of: treating a dependency whose resolution is not known as resolved, which would drop focus from work that may still stand in the goal's way and disagree with readiness.
- Topics: goals, derived-state, tickets, v2
