# 2026-12-02 · NXS-185 · The move refuses to resolve closed items without a git it can read

- Decided by: coder on NXS-185
- Why: a closed item is `canceled` only when no base-branch commit names its v1 id, which only the checkout's git can say. Without a checkout, or with one git cannot read, `closed_items::resolve` returns `NoGit` and writes nothing, so no done item is written as `canceled` for ever. A base branch with no commit yet still resolves, every closed item as `canceled`.
- Instead of: writing every closed item as `canceled` when git cannot be read.
- Topics: migration, git
