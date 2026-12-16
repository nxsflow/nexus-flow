//! `cargo xtask set-version <version> [--no-lock]` (NXS-356): write a full version
//! (`X.Y.Z`, `X.Y.Z-alpha.N` or `X.Y.Z-beta.N`) into the build checkout. CI runs it with the
//! version from the tag right before it builds; nothing it writes is committed, so the committed
//! manifests keep the plain `X.Y.Z` that `cargo xtask version check` holds them to.
//!
//! It sets `[workspace.package] version` in `Cargo.toml` and, unless `--no-lock`, the `version`
//! of every workspace member that inherits it in `Cargo.lock` (the `[[package]]` blocks without
//! a `source`). That is what `cargo update --workspace` would write when only the version
//! changed, without cargo, a registry index or the network.
//!
//! It also marks the build as released: `[env] NXS_RELEASED = "<version>"` in
//! `.cargo/config.toml`, which `nxs` reads at build time to offer the manufakt.io stages of its
//! release ring; a build from source, which never runs set-version, offers both (RFC 0012, "Which
//! endpoints a build offers"; NXS-536).

use std::path::Path;

use anyhow::{bail, Context, Result};

use crate::release_version::Version;
use crate::version::{inheriting_member_names, read_doc, write_atomic};

/// Write `version` into the manifests, and into `Cargo.lock` when `lock` is set. Every file is
/// read and checked before any is written.
pub fn set(root: &Path, version: &str, lock: bool) -> Result<()> {
    Version::parse(version).with_context(|| format!("refusing to set version {version:?}"))?;

    let manifest_path = root.join("Cargo.toml");
    let mut manifest = read_doc(&manifest_path)?;
    let package = manifest
        .get_mut("workspace")
        .and_then(|w| w.get_mut("package"))
        .and_then(|p| p.as_table_like_mut())
        .context("Cargo.toml has no [workspace.package]")?;
    if package.get("version").is_none() {
        bail!("Cargo.toml has no [workspace.package] version");
    }
    package.insert("version", toml_edit::value(version));

    let lock_doc = if lock {
        Some(set_in_lock(root, version)?)
    } else {
        None
    };

    let cargo_config = released_mark(root, version)?;

    write_atomic(&manifest_path, &manifest.to_string())?;
    if let Some(doc) = lock_doc {
        write_atomic(&root.join("Cargo.lock"), &doc.to_string())?;
    }
    std::fs::create_dir_all(root.join(".cargo")).context("creating .cargo")?;
    write_atomic(&root.join(".cargo/config.toml"), &cargo_config.to_string())?;
    Ok(())
}

/// `.cargo/config.toml`, or a new one, with `[env] NXS_RELEASED` set to `version`.
fn released_mark(root: &Path, version: &str) -> Result<toml_edit::DocumentMut> {
    let path = root.join(".cargo/config.toml");
    let mut doc = match path.exists() {
        true => read_doc(&path)?,
        false => toml_edit::DocumentMut::new(),
    };
    let env = doc
        .entry("env")
        .or_insert(toml_edit::table())
        .as_table_like_mut()
        .context(".cargo/config.toml has an env that is not a table")?;
    env.insert("NXS_RELEASED", toml_edit::value(version));
    Ok(doc)
}

/// `Cargo.lock` with `version` on every member that inherits the workspace version.
fn set_in_lock(root: &Path, version: &str) -> Result<toml_edit::DocumentMut> {
    let members = inheriting_member_names(root)?;
    let mut doc = read_doc(&root.join("Cargo.lock"))?;
    let packages = doc
        .get_mut("package")
        .and_then(|p| p.as_array_of_tables_mut())
        .context("Cargo.lock has no [[package]] entries")?;

    // A member whose name a registry package shares would be named with its version wherever the
    // lock refers to it, and those references are not rewritten here.
    for pkg in packages.iter() {
        let name = pkg.get("name").and_then(|n| n.as_str()).unwrap_or_default();
        if pkg.contains_key("source") && members.iter().any(|m| m == name) {
            bail!(
                "Cargo.lock has a registry package {name}, which shares its name with a workspace \
                 crate; set-version cannot rewrite such a lock without cargo"
            );
        }
    }

    let mut found = Vec::new();
    for pkg in packages.iter_mut() {
        let name = pkg.get("name").and_then(|n| n.as_str()).unwrap_or_default();
        if !pkg.contains_key("source") && members.iter().any(|m| m == name) {
            found.push(name.to_owned());
            pkg["version"] = toml_edit::value(version);
        }
    }
    for member in &members {
        if !found.contains(member) {
            bail!("{member} inherits the workspace version but has no entry in Cargo.lock");
        }
    }
    Ok(doc)
}

#[cfg(test)]
#[path = "set_version_tests.rs"]
mod tests;
