# 2026-11-30 · NEX-146 · An agent may not set proposed on a goal in focus

- Decided by: coder on NEX-146; provisional until pm or the owner says otherwise
- Why: RFC 0005, "Status", refuses an agent or a sub-agent any status other than `proposed`, and any move in the order, with `goal_change_needs_a_person`. A goal in focus that becomes `proposed` leaves the order, so `nxs goal status` counts it as a move and refuses it for an agent; the RFC does not say which rule wins, and the refusal is the safe reading, since the order is the owner's lever. An agent still sets `proposed` on a goal that is `later`, `reached` or `dropped`, as the RFC says.
- Instead of: letting an agent set `proposed` on any goal, which takes a goal out of focus and changes what every agent of the group takes on next.
- Topics: goals, members, ranking, store, v2
