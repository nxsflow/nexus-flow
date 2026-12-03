# 2026-12-03 · NXS-282 · The seam re-exports the wrong-kind refusal for the CLI

- Decided by: coder on NXS-282
- Why: the CLI reads a wrong-kind refusal's code from `WrongSpace`, which reaches it inside `DecisionError`, `MemberError` and `CoordinationError::Write(WriteError)`; the CLI depends only on the seam, so the seam names `WriteError`, `WrongSpace` and `SpaceKind`, as it names the store's other error types. `space_kind_unknown` cannot be reached from the CLI, which writes only into spaces `nexus-flow.toml` names or that carry their kind's marker, so its test is at the CLI's mapping in `error.rs`, not end to end.
- Instead of: making the store a dependency of `nxs-v2`, which would bypass the seam; or reading the code from the refusal's message text.
- Topics: error-codes, spaces, nxs
