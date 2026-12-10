# 2026-12-10 · NXS-360 · cargo xtask cut works in a worktree of its own

- Decided by: coder on NXS-360
- Why: NoCentralDB's `cut.mjs` switches the checkout to `release/X.Y` and back, and so refuses a dirty tree and a detached `HEAD`. `cargo xtask cut` sets the version in a temporary `git worktree` of the branch instead, so the checkout pm runs it from keeps its branch, index and files, whatever is in them, and nothing that follows the cut can land on the release branch by accident. The version commit is `Set the version to X.Y.Z on release/X.Y` with a `Role:` trailer (`--role`, default `pm`, who cuts). The bump is `cargo xtask version set` with its fragment check, as NXS-356 left it for the cut. A failure before the commit deletes the branch the cut created, so a second try starts clean; the next steps it prints are the push, the raise of `main` to `X.(Y+1).0` with `skip-changes`, and the beta tag.
- Instead of: switching branches in the caller's checkout, as NoCentralDB does.
- Topics: release, git, branching
