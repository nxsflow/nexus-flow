# 2026-12-10 · NXS-360 · A stable is built from its own tag, and promote.yml goes

- Decided by: coder on NXS-360
- Why: A stable's `nxs` must report `X.Y.Z`, and its last beta's reports `X.Y.Z-beta.N`, so the beta's bytes cannot be copied to the stable channel as `promote.yml` did with v1's plain-versioned betas. `release.yml` builds, signs and publishes the stable from its tag `vX.Y.Z` on `release/X.Y`, as NoCentralDB does; `verify-tag` (V5, V6) holds its product code to the last beta's, and the stable becomes the latest GitHub release there. `promote.yml`, which flipped a prerelease and copied it, `promote-release.sh`, its harness and `promote-ci.yml` leave with it: left in place, `promote.yml` would fire on the stable's `release: released` and look for a beta of `X.Y.Z` that no longer exists under that name. `pr-checks`' version check takes a beta tag of the workspace version, so a pushed beta tag stays green there.
- Instead of: keeping build-once-promote, with a stable that reports a beta's version, or keeping `promote.yml` beside the new path.
- Topics: release, ci
