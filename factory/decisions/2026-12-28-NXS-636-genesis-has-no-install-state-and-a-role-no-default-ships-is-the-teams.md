# 2026-12-28 · NXS-636 · GENESIS has no install state, and a role no default ships is the team's

- Decided by: coder on NXS-636, told to pm
- Why: RFC 0013 types `FactoryPart.installState` as `"current" | "older_default" | "team" | "retired"`, from the shipped hashes, but some parts have no shipped hash. GENESIS is written by `nxs genesis create`, never by the install, so it answers `null`, as the type the browser package already exports allows. A role the team added was written by the team, so it is `team`, or `retired` once retired, as the install would find it. `factoryInstall(spaceId)` answers the install's report without `files`: the browser has no checkout, so it never writes the merge gate's workflow.
- Instead of: `team` for GENESIS, which would read as a changed default although nexus-flow ships none into the space; `null` for a team's role, which would hide that the team wrote it.
- Topics: factory
