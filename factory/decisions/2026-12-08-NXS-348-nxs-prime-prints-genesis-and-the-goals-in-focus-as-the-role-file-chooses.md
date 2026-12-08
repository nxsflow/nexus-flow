# `nxs prime` prints GENESIS.md and the goals in focus, as the role file chooses

- Date: 2026-12-08
- Ticket: NXS-348
- Decided by: the owner ("Q1 (c). Q2 soll auch durch die Rolle bestimmt werden und im Übergang die GOALS.md selbst. Q3 ja.")

## Decision

A role file's `prime` block gains two keys. Each takes `full`, `pointer` or `none`:

- `genesis`: `nxs prime` prints `factory/GENESIS.md` in full, or prints a pointer to it.
- `goals`: `nxs prime` prints the goals in focus in the owner's order, or a pointer to them. Until the goals module exists, it prints `factory/GOALS.md` itself.

The two parts come after the role and before the tickets. When a key is absent, its part is absent too.

pm's role file takes `full` for both. A coder's role file takes `pointer`.

pm reads GOALS.md at the start (question 3).

## Not taken

- GENESIS.md always in full.
- A pointer only.
- The goals only once RFC 0005's module exists.
