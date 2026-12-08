---
type: internal
tickets: [NXS-356]
---
The workspace version is `0.700.0`, and committed manifests hold only the plain `X.Y.Z`. CI writes the full version from the tag (`X.Y.Z-alpha.N`, `X.Y.Z-beta.N` or `X.Y.Z`) into its build checkout with `cargo xtask set-version`, which also sets the workspace members in `Cargo.lock` without the network, and `cargo xtask next-version` computes the next alpha or beta tag from the fragments, the workspace version, the last release in `release-notes/index.json` and the existing tags.
