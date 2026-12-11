# 2026-12-11 · NXS-361 · pm merges the notes PR of an approved beta, and every other release PR waits for the owner

- Decided by: coder on NXS-361
- Why: The owner decided that pm merges the notes after the owner approved a beta package (NXS-350), so CONFIG.md's merge rule names that PR as an exception, and pm.md lists it among the PRs pm merges itself. No decision gives pm any other release PR: the raise of `main` changes `Cargo.toml` and `Cargo.lock` (CODEOWNERS), the stable notes PR is part of what the owner confirms before the stable tag, a fix on `release/X.Y` is product code, and the commit-back PR needs the owner to close and re-open it before its checks start. Each of them waits for the owner under the merge rule, a PR against `release/X.Y` as much as one against `main`.
- Instead of: letting pm merge the commit-back PR or the stable notes PR as well, which would widen pm's merge rights without the owner's call, or leaving PRs against `release/X.Y` outside the merge rule, which the ruleset on `release/*` (NXS-433) enforces only in part: it requires the PR, the checks and a code owner's review of CODEOWNERS paths, not who merges.
- Topics: release, factory, merge
