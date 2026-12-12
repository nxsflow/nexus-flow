# 2026-12-12 · NXS-427 · An imported ticket's and note's author is `linear:<name>`, with no mapping to a member or an account

- Decided by: pm
- Why: Linear names the user whose key wrote, and agents used the owner's key, so every NXS ticket and comment names the owner. Mapping that name to the owner's account would write an identity Linear never recorded for the agents' comments. The prefix tells a Linear author from a member id, as `v1:` tells a v1 author (RFC 0002, "Who created a ticket"). A comment without a user is `linear:` and its bot's name, or `linear:unknown`. The report's `not_carried` names it.
- Instead of: mapping the name to the owner's account, which RFC 0008 rejected for v1 authors for the same reason.
- Topics: tickets, migration, linear, identity
