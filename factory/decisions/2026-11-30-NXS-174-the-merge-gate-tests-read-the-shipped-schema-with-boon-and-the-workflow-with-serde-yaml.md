# 2026-11-30 · NXS-174 · The merge gate's tests read the shipped schema with boon and the workflow with serde_yaml

- Decided by: coder on NXS-174
- Why: the acceptance asks that `verdict.schema.json` validate the RFC's example verdict and reject the invalid verdicts, which only a JSON Schema validator can show; boon validates draft 2020-12 and is small and dual-licensed MIT or Apache-2.0. `serde_yaml` 0.9 is already in the workspace (chat, run-engine, xtask), so the lockfile gains no second YAML reader. Both are dev-dependencies of `nexus-flow-merge-gate` only: no binary ships them, and `deny.toml` leaves dev-dependencies out of its checks (boon 0.6 brings `borrow-or-share`, MIT-0; boon 0.5 would bring `idna` 0.5, which has an advisory).
- Instead of: the `jsonschema` crate (more dependencies, an HTTP client among its defaults); ajv in `agent-sidecar/` (a Node test outside the crate that owns the gate); checking the workflow by text search alone (a key could move without the test noticing).
- Topics: merge-gate, templates, dependencies
