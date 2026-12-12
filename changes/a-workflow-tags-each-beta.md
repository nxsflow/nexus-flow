---
type: internal
tickets: [NXS-443]
---
`tag-beta.yml` tags a beta: dispatched from `main` with the version `X.Y.Z-beta.N` and the commit, it refuses unless the tag is new, `cargo xtask verify-tag` passes for it on `release/X.Y` and `ci.yml` is green for the commit, then creates the annotated tag and runs `release.yml` for it through `workflow_call`. `release.yml` resolves the tag and its commit in `meta` for a tag push and for that call alike, and every job checks out the tagged commit.
