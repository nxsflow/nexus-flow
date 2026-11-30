# 2026-11-30 · NEX-146 · An agent may not set proposed on a goal in focus, decided by the owner

- Decided by: Carsten, on NXS-146 (NEX-146), 2026-11-30, answer (a)
- Why: a goal in focus that becomes `proposed` leaves the order, and the order is the owner's lever (RFC 0005, "Status"), so `nxs goal status` counts it as a move and refuses it for an agent or a sub-agent with `goal_change_needs_a_person`. An agent still sets `proposed` on a goal that is `later`, `reached` or `dropped`. RFC 0005 says so in "Status" and "Decisions".
- Instead of: (b) letting an agent set `proposed` on any goal, which takes a goal out of focus and changes what every agent of the group takes on next.
- Topics: goals, members, ranking, store, v2
- Supersedes: 2026-11-30-NEX-146-an-agent-may-not-set-proposed-on-a-goal-in-focus.md
