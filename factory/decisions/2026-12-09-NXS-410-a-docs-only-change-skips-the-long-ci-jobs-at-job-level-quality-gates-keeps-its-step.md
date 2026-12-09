# 2026-12-09 · NXS-410 · A docs-only change skips the long CI jobs at job level, and quality-gates keeps its step

- Decided by: coder on NXS-410, building the owner's approval of NXS-409 E (2026-12-09)
- Why: under NEX-36 each long job started a runner, and service containers, only to skip its steps. `lint` now runs `.github/scripts/docs-only.sh` once, with the same allowlist and events, and its `docs_only` output skips these jobs at job level, so they start no runner: `postgres-parity`, `postgres-tls`, `dynamodb-local`, `relay-install-dynamodb`, `macOS tests (hosted)` and `Platform gates (windows-latest)`. A skipped job reports as passing, so the required checks still report. `lint`'s notice and job summary name the skipped jobs and say why, which a skipped check alone would not. `quality-gates`, the main required check, keeps its own step and ends green under its own name, saying what it skipped. The self-hosted `platform-gates-macos` and the facade step in `pr-checks` keep their own steps too. The allowlist, the events and the fail-closed cases are unchanged from NEX-36.
- Instead of: keeping the step-level skip in every job (a billed runner per job for nothing), or skipping `quality-gates` at job level too (a required check green with no reason on it).
- Topics: ci, gates, docs
- Supersedes: 2026-11-15-NEX-36-ci-skips-the-heavy-jobs-on-a-docs-only-change.md
