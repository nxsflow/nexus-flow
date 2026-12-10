# 2026-12-10 · NXS-424 · No push run is docs-only

- Decided by: coder on NXS-424
- Why: `docs-only.sh` let a docs-only push to the base branch skip the heavy jobs. That was safe while the base was `v2`, which cut no release. Now the base is `main`, and a release trusts a green push run on `main` to be the full gate (`require-green-ci.sh`), so every push runs in full. The proven-tree skip (NXS-410) still saves the rerun when the merged PR's full gate tested the same tree. A pull request and a dispatch on another branch can still be docs-only, and a dispatch is compared with `main`.
- Instead of: letting docs-only pushes to `main` skip the heavy jobs, so a release could be tagged on a push run that never ran the release-profile tests.
- Topics: ci, gates, docs, release
