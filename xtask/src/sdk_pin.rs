//! The pin of NoCentralDB's Rust SDK (NEX-88, RFC 0001 "The dependency on NoCentralDB", as the
//! owner answered NEX-211; NXS-578): the workspace `Cargo.toml` names the SDK, and any other
//! NoCentralDB crate it names (`ncdb-*`), all at the same pin: either from crates.io at an exact
//! version, `"=<major>.<minor>.<patch>"`, or, for NoCentralDB's alphas, which are never on
//! crates.io, from NoCentralDB's repository at one release tag,
//! `{ git = "https://github.com/nocentraldb/nocentraldb", tag = "v<major>.<minor>.<patch>[-pre]" }`.
//! Never a range, a branch, a revision, another repository, a path or another registry. The pin
//! moves one pull request at a time, and this check fails on any other form.

use anyhow::{bail, Context, Result};

/// The SDK's package name, as the workspace `Cargo.toml` names it.
pub const SDK: &str = "nocentraldb";

/// NoCentralDB's repository, the one git source a pin may name.
pub const REPOSITORY: &str = "https://github.com/nocentraldb/nocentraldb";

/// Check the NoCentralDB entries in `[workspace.dependencies]` of the workspace manifest `text`,
/// and return the SDK's pin: its exact version requirement, or its tag.
pub fn check(text: &str) -> Result<String> {
    let doc: toml_edit::DocumentMut = text.parse().context("Cargo.toml is not valid TOML")?;
    let deps = doc
        .get("workspace")
        .and_then(|w| w.get("dependencies"))
        .and_then(|d| d.as_table_like());
    let Some(deps) = deps else {
        bail!("Cargo.toml has no `[workspace.dependencies]`: the SDK `{SDK}` is pinned there");
    };
    let mut sdk = None;
    let mut pins = Vec::new();
    for (name, entry) in deps.iter() {
        if name == SDK || name.starts_with("ncdb-") {
            let pin = pin(name, entry)?;
            if name == SDK {
                sdk = Some(pin.clone());
            }
            pins.push((name.to_owned(), pin));
        }
    }
    let sdk = sdk.with_context(|| {
        format!("`[workspace.dependencies]` names no `{SDK}`: the SDK is pinned there")
    })?;
    if let Some((name, other)) = pins.iter().find(|(_, pin)| *pin != sdk) {
        bail!("`{name}` is pinned at `{other}` and `{SDK}` at `{sdk}`: every NoCentralDB crate takes the SDK's pin");
    }
    Ok(sdk)
}

/// The pin of one NoCentralDB entry: an exact crates.io version, or a tag of [`REPOSITORY`].
fn pin(name: &str, entry: &toml_edit::Item) -> Result<String> {
    let git = entry
        .as_table_like()
        .and_then(|table| table.get("git").map(|git| (table, git)));
    let Some((table, git)) = git else {
        return exact_version(name, entry);
    };
    if git.as_str() != Some(REPOSITORY) {
        bail!("`{name}` names another git source than `{REPOSITORY}`");
    }
    for key in [
        "branch",
        "rev",
        "version",
        "path",
        "registry",
        "registry-index",
    ] {
        if table.contains_key(key) {
            bail!("`{name}` names a `{key}` beside its git source: a git pin names one `tag` and nothing else");
        }
    }
    let Some(tag) = table.get("tag").and_then(|tag| tag.as_str()) else {
        bail!("`{name}` names no `tag`: a git pin names one release tag, `v<major>.<minor>.<patch>[-pre]`");
    };
    if !tag
        .strip_prefix('v')
        .is_some_and(|v| is_exact(&format!("={v}")))
    {
        bail!("`{name}` names the tag `{tag}`: a git pin names one release tag, `v<major>.<minor>.<patch>[-pre]`");
    }
    Ok(tag.to_owned())
}

/// The version requirement of one NoCentralDB entry, when it is an exact crates.io version.
fn exact_version(name: &str, entry: &toml_edit::Item) -> Result<String> {
    let req = match entry.as_table_like() {
        None => entry.as_str(),
        Some(table) => {
            for key in [
                "git",
                "branch",
                "tag",
                "rev",
                "path",
                "registry",
                "registry-index",
            ] {
                if table.contains_key(key) {
                    bail!("`{name}` names a `{key}`: it is pinned from crates.io, at an exact version");
                }
            }
            table.get("version").and_then(|v| v.as_str())
        }
    };
    let Some(req) = req else {
        bail!("`{name}` has no version: pin it as `\"=<major>.<minor>.<patch>\"`");
    };
    if !is_exact(req) {
        bail!("`{name}` requires `{req}`: pin it at one exact version, `\"=<major>.<minor>.<patch>\"`");
    }
    Ok(req.to_string())
}

/// `=MAJOR.MINOR.PATCH`, with an optional `-pre` and `+build`, and nothing else.
fn is_exact(req: &str) -> bool {
    let Some(version) = req.strip_prefix('=') else {
        return false;
    };
    let core = version.split(['-', '+']).next().unwrap_or_default();
    let numbers: Vec<&str> = core.split('.').collect();
    let suffix = &version[core.len()..];
    numbers.len() == 3
        && numbers
            .iter()
            .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        && suffix
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'+' | b'.'))
}

#[cfg(test)]
#[path = "sdk_pin_tests.rs"]
mod tests;
