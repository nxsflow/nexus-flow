# 2026-12-09 · NXS-393 · Decision files without a v1 workspace move in a run of their own

- Decided by: Carsten (on NXS-393, 2026-12-09)
- Why: a repository with `factory/decisions/` and no v1 workspace moves its decision files in a run like any other. Its `migrationRun` has `workspace` `decisions:<repository space id>`, so `byWorkspace` finds it and no v1 workspace collides with it, and an empty `replica`; its report has `workspace` `null` and 0 ops and memories. A later run moves only the files merged since. A v1 workspace that turns up later gets a run of its own, and files that already have records are not moved again (RFC 0008, "The decision files").
- Instead of: refusing until the team has a v1 workspace, which a team that only kept decision files in git would never have.
- Topics: migration
