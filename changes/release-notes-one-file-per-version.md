---
type: internal
tickets: [NXS-359]
---
The curated release notes of a version live in `release-notes/X.Y.Z.md`, one file from its first beta to its stable, and `release-notes/index.json` lists every published beta and stable in the shape `cargo xtask next-version` reads. `cargo xtask draft-notes X.Y.Z` drafts the file from the fragments: for the first beta the skeleton (new in this version, one section per feature, the fixed bugs the previous beta carried, known issues), for a later beta the changes since the beta before, and with `--stable` the fixed bugs the previous stable carried.
