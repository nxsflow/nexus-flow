---
type: internal
tickets: [NXS-443]
---
`tag-beta.yml` tags a beta: dispatched from `main` with the version `X.Y.Z-beta.N` and the commit, it refuses unless the tag is new, `cargo xtask verify-tag` passes for it on `release/X.Y` and `ci.yml` is green for the commit. Then it creates the annotated tag with the token of the dedicated release-tag GitHub App, and that tag push starts `release.yml` as any beta tag push does.
