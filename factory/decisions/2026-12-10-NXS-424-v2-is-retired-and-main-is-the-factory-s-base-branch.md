# 2026-12-10 · NXS-424 · v2 is retired, and main is the factory's base branch

- Decided by: Carsten
- Why: v2 moved onto main (#430) and v0.700.0-alpha.1 was published from main, so a second long-lived branch only doubled the merges. Every ticket branch now starts from `main` and every PR targets it. `pr-checks` runs commit-roles on PRs against `main`, with nothing excluded, since what is on `main` is the base. CI's push runs, the proven-tree skip and a dispatch's comparisons name `main` alone, and the weekly merge of `main` into `v2` ends. The owner moves the commit-roles ruleset to `main` and deletes `v2`'s rulesets and the branch. Only the branch is retired: v2 the product, its binary, model and engine keep their name.
- Instead of: keeping `v2` as the factory's base and merging it into `main` for every release.
- Topics: factory, branching, ci, branch-protection, merge-rule
- Supersedes: 2026-11-16-no-ticket-v2-has-its-own-ruleset-that-requires-commit-roles.md
