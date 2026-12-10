# 2026-12-03 · NXS-184 · The move reads decision files from the local base branch, else origin's

- Decided by: coder on NXS-184
- Why: RFC 0008 reads the files from "the commit the base branch points at". The move takes `refs/heads/<base>`, and `refs/remotes/origin/<base>` only when the checkout has no local branch of that name; with neither, there are no files to move. A checkout git cannot read stops the move with `NoGit`, as the closed-items pass does.
- Instead of: the newest of every tip, local and remote, which may hold decisions the local checkout has not pulled; or the working tree, which holds decisions of an unmerged branch.
- Topics: migration, decisions, git
