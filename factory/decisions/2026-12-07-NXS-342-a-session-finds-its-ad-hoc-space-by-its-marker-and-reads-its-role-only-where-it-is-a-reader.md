# 2026-12-07 · NXS-342 · A session finds its ad-hoc space by its marker and reads its role only where it is a reader

- Decided by: coder on NXS-342
- Why: `nexus-flow.toml` names no ad-hoc space, so the store finds the ad-hoc spaces a database holds among every space NoCentralDB lists, by their `spaceKind` marker (`ad-hoc`), and `nxs prime` takes the record from the first of them, in space-id order, where the session is a reader and has a record. A space the session created itself would make it an admin there, and its writes into the repository space make it a writer there, so neither can give it another role.
- Instead of: writing the ad-hoc space's id into the session's local settings, which the session can edit; reading the record from any ad-hoc space the session is a member of, whatever its role there.
- Topics: members, roles, sessions, prime
