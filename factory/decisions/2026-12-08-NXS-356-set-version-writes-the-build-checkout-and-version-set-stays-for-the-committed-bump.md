# 2026-12-08 · NXS-356 · set-version writes the build checkout, and version set stays for the committed bump

- Decided by: coder on NXS-356
- Why: `cargo xtask set-version <v> [--no-lock]` takes a full version with its stage and writes only `[workspace.package] version` and the inheriting members in `Cargo.lock` (edited with toml_edit, every other byte kept), so it runs offline in a fresh runner and is never committed. The committed bump of a plain `X.Y.Z`, which also checks the fragments and regenerates `docs/generated`, stays `cargo xtask version set` until NXS-360's cut takes it over. The workspace's path dependencies carry no version requirement, so a prerelease version resolves without the `=X.Y.Z` pins NoCentralDB writes into `[workspace.dependencies]`; no crate here goes to crates.io.
- Instead of: making `version set` accept a stage suffix, which would let a stage reach a committed manifest, or pinning path dependencies as NoCentralDB does.
- Topics: release, versioning
