//! `cargo xtask set-version <version> [--no-lock]` (NXS-356): write a full version
//! (`X.Y.Z`, `X.Y.Z-alpha.N` or `X.Y.Z-beta.N`) into the build checkout. CI runs it with the
//! version from the tag right before it builds; nothing it writes is committed, so the committed
//! manifests keep the plain `X.Y.Z` that `cargo xtask version check` holds them to.
//!
//! It sets `[workspace.package] version` in `Cargo.toml` and, unless `--no-lock`, the `version`
//! of every workspace member that inherits it in `Cargo.lock` (the `[[package]]` blocks without
//! a `source`). That is what `cargo update --workspace` would write when only the version
//! changed, without cargo, a registry index or the network.

use std::path::Path;

use anyhow::Result;

/// Write `version` into the manifests, and into `Cargo.lock` when `lock` is set. Every file is
/// read and checked before any is written.
pub fn set(_root: &Path, _version: &str, _lock: bool) -> Result<()> {
    todo!()
}

#[cfg(test)]
#[path = "set_version_tests.rs"]
mod tests;
