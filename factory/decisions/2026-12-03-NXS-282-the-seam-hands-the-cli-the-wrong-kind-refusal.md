# 2026-12-03 · NXS-282 · The seam hands the CLI the wrong-kind refusal

- Decided by: coder on NXS-282
- Why: the CLI reads a wrong-kind refusal's code from `WrongSpace`, which reaches it inside `DecisionError`, `MemberError` and `CoordinationError::Write(WriteError)`; the CLI depends only on the seam, so the seam re-exports `WrongSpace` and `SpaceKind`, and, since it re-exports nothing of the store's write path (RFC 0003, "Append-only"), gives the refusal inside a `CoordinationError` through `coordination_wrong_space` instead of naming `WriteError`. `space_kind_unknown` cannot be reached from the CLI, which writes only into spaces `nexus-flow.toml` names or that carry their kind's marker, so its test is at the CLI's mapping in `error.rs`, not end to end.
- Instead of: re-exporting `WriteError`, which the append-only checks refuse; making the store a dependency of `nxs-v2`, which would bypass the seam; or reading the code from the refusal's message text.
- Topics: error-codes, spaces, nxs
