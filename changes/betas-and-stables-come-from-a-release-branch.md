---
type: internal
tickets: [NXS-360]
---
Betas and stables are published only from `release/X.Y`. `cargo xtask cut X.Y.Z` creates the branch or sets a patch version on it; `release.yml` checks every beta or stable tag with `cargo xtask verify-tag` before it builds anything, publishes a beta on the `beta` channel as a GitHub prerelease and a stable on the `stable` channel as the latest release, and then opens the pull request that writes `release-notes/index.json` (and, after a stable, the notes archive and the removal of the shipped fragments) back to `main`. `cargo xtask promotion-check X.Y.Z` prints the promotion conditions of a stable. `promote.yml`, which flipped a prerelease to stable, is gone.
