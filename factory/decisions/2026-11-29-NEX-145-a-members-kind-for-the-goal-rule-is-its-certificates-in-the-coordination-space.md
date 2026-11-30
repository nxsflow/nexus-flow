# 2026-11-29 · NEX-145 · A member's kind for the goal rule is its certificate's in the coordination space

- Decided by: coder on NEX-145
- Why: RFC 0005 refuses `goal_change_needs_a_person` for an agent or a sub-agent. NoCentralDB 0.1.0-beta.1 takes the database's own kind from how it is opened, and nexus-flow opens pm's database as a device, while the kind its account signed is in the certificate. So the store reads the kind of the member it runs as from the coordination space's member list, as `nxs member list` prints it.
- Instead of: the kind the database was opened with, under which pm would count as a person.
- Topics: goals, members, nocentraldb, store, v2
