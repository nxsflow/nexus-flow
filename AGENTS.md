# Agent Instructions

## Your first command: `nxs prime`

Every session runs `nxs prime` as its first command, before it reads or does anything else, and runs it again as its first command after Claude Code has compacted its context. Read its whole output, to the end: it prints the rules in force. No hook runs it for you (decision `2026-12-05-NXS-326-no-hook-agents-md-asks-every-session-to-run-nxs-prime.md`), and pm counts the sessions that skip it.

- Where `nxs` is not installed, as in a Claude Code cloud session, run it from this repository: `cargo run -q -p nxs-v2 -- prime`.
- Until this repository is a nexus-flow v2 workspace (no `nexus-flow.toml` at its root), `nxs prime` has nothing to read and answers `no_workspace`. Run `cargo xtask decisions --current --index` as your first command instead: it prints the same index of the decisions in force.

## The software factory

Work in this repository follows the software factory. Before any work, read `factory/FACTORY.md`, `factory/CONFIG.md` and `factory/GENESIS.md`, and the index of the decisions in force that `nxs prime` printed. A pm session reads `factory/roles/pm.md`, a coding session `factory/roles/coder.md`.

GENESIS.md describes the product's target state; FACTORY.md and CONFIG.md describe how work moves here today. The project's durable rules are decisions in force in `factory/decisions/`: read in full the ones your work touches (`--ticket`, `--topic`).
