# 2026-11-30 · NXS-140 · The shipped factory texts run on nxs, and leave every team value to CONFIG.md

- Decided by: coder on NXS-140
- Why: the defaults are installed into repositories that run on nexus-flow, so FACTORY.md and the roles name the `nxs` commands the decided RFCs design for each step (tickets, decisions, members, the merge gate's verdict, the daily note), also where a command is not built yet, instead of a tracker or a framework of their own; what differs between teams (the owner, the gate command, the agent framework, the agent account, the language) is a line in CONFIG.md marked to fill in, and nothing of this repository's own factory (its tracker, its ticket ids, its commit trailers, its framework) is in them. A test holds the texts free of this repository's names.
- Instead of: copying this repository's factory files, which run on a tracker and a framework no other team is assumed to use; or texts that name no command, which would leave each team to find how its factory maps onto `nxs`.
- Topics: factory, templates
