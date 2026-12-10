# 2026-12-09 · NXS-359 · commit-roles skips merge commits by their parents, not only by --no-merges

- Decided by: coder on NXS-359, as pm asked
- Why: On the runner's git 2.56.1, `git log --no-merges` listed the merge commit 4ee331a (parents 786f0a5 and 405d2b4) of PR #423, so `pr-checks` named it as lacking a `Role:` trailer (run 48433389766, also after a re-run). The same command leaves it out on git 2.43. The check now asks for `%P` in its log format and skips every record with more than one parent itself, and keeps `--no-merges` too.
- Instead of: trusting `--no-merges` alone, or pinning the runner's git version.
- Topics: ci, git, factory
