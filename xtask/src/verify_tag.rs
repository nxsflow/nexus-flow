//! `cargo xtask verify-tag --tag <tag> --commit <sha> [--remote <name>] [--json]` (NXS-360): the
//! refusal rules of `release.yml` for a pushed beta or stable tag, NoCentralDB's eight rules
//! (`scripts/release/verify-tag.mjs`). `release.yml` runs it on the tagged commit before anything
//! is built. Everything is read with git at `<commit>` and from the remote-tracking branch
//! `<remote>/release/X.Y`, never from the working tree. The rules run in this order and stop at
//! the first that fails:
//!
//! - **V1** The tag is `vX.Y.Z` or `vX.Y.Z-beta.N`; an alpha tag is not published here.
//! - **V2** `X.Y.Z` is the workspace version (`[workspace.package] version`) at `<commit>`.
//! - **V3** `<commit>` is reachable from `<remote>/release/X.Y`.
//! - **V4** (stable) a `vX.Y.Z-beta.N` tag exists: every stable passes through beta.
//! - **V5** (stable) `<commit>` is the head of `<remote>/release/X.Y`.
//! - **V6** (stable) since the last beta (the highest `vX.Y.Z-beta.N`, by number) only
//!   `release-notes/` and `changes/` changed.
//! - **V7** (stable) `changes/` holds no fragment at `<commit>`: the final notes PR removes them.
//! - **V8** `release-notes/X.Y.Z.md` exists at `<commit>`.
//!
//! The answer names the stage (`beta` or `release`), the plain version, and the last beta: for a
//! stable the beta V6 compared against, for a beta the highest beta of the same version below it.

use std::path::Path;
use std::process::Command;

use anyhow::{bail, Context, Result};
use serde::Serialize;

use crate::next_version::{git, is_fragment, workspace_version};
use crate::release_version::{Stage, Version};

/// What [`verify`] reads.
#[derive(Clone, Debug)]
pub struct Opts {
    /// The pushed tag, `vX.Y.Z` or `vX.Y.Z-beta.N`.
    pub tag: String,
    /// The tagged commit.
    pub commit: String,
    /// The remote whose `release/X.Y` the commit must be on, such as `origin`.
    pub remote: String,
}

/// The answer, printed as JSON with `--json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Verified {
    /// `beta` or `release`.
    pub stage: String,
    /// The plain `X.Y.Z`.
    pub version: String,
    /// For a stable, the beta it is compared against; for a beta, the highest beta of the same
    /// version below it, or none.
    pub last_beta: Option<String>,
}

/// Check that `opts.tag` on `opts.commit` may be published (V1 to V8); the first rule that
/// fails is the error.
pub fn verify(root: &Path, opts: &Opts) -> Result<Verified> {
    let tag = &opts.tag;
    // V1
    let parsed = Version::from_tag(tag)
        .ok()
        .with_context(|| format!("unknown tag shape {tag}; expected vX.Y.Z or vX.Y.Z-beta.N"))?;
    if let Stage::Alpha(_) = parsed.stage {
        bail!("{tag}: alpha tags are not published by release.yml");
    }
    let version = parsed.plain();
    let commit = resolve(root, &opts.commit)
        .with_context(|| format!("--commit {} is not a commit", opts.commit))?;

    // V2
    let workspace = workspace_version(root, &commit).with_context(|| format!("{tag}"))?;
    if workspace != version {
        bail!(
            "{tag}: version {version} is not the workspace version {workspace} in Cargo.toml at {}",
            opts.commit
        );
    }

    // V3
    let line = format!("release/{}.{}", version.major, version.minor);
    let remote_line = format!("{}/{line}", opts.remote);
    let branch = resolve(root, &format!("refs/remotes/{remote_line}"))
        .with_context(|| format!("{tag} is not on {line}: {remote_line} does not exist"))?;
    if !is_ancestor(root, &commit, &branch)? {
        bail!("{tag} is not on {line}");
    }

    let betas = betas_of(root, &version)?;
    let last_beta = match parsed.stage {
        Stage::Release => {
            // V4
            let Some(last) = betas.first() else {
                bail!("no beta of {version} exists; every release passes through beta");
            };
            let last = format!("v{last}");
            // V5
            if commit != branch {
                bail!("a release is tagged on the head of {line}, which is {branch}");
            }
            // V6
            let changed = git(
                root,
                &["diff", "-z", "--name-only", "--no-renames", &last, &commit],
            )?;
            let outside: Vec<&str> = changed
                .split('\0')
                .filter(|p| !p.is_empty())
                .filter(|p| !p.starts_with("release-notes/") && !p.starts_with("changes/"))
                .collect();
            if !outside.is_empty() {
                bail!(
                    "since {last} the following paths changed outside release-notes/ and \
                     changes/: {}",
                    outside.join(", ")
                );
            }
            // V7
            let left = fragments_at(root, &commit)?;
            if !left.is_empty() {
                let count = match left.len() {
                    1 => "1 fragment is".to_owned(),
                    n => format!("{n} fragments are"),
                };
                bail!(
                    "{count} still in changes/ at {tag}; the final notes PR removes them: {}",
                    left.join(", ")
                );
            }
            Some(last)
        }
        _ => betas.iter().find(|b| **b < parsed).map(|b| format!("v{b}")),
    };

    // V8
    let notes = format!("release-notes/{version}.md");
    let listed = git(root, &["ls-tree", "--name-only", &commit, "--", &notes])?;
    if listed.trim().is_empty() {
        bail!("{notes} does not exist at {tag}");
    }

    Ok(Verified {
        stage: match parsed.stage {
            Stage::Release => "release",
            _ => "beta",
        }
        .to_owned(),
        version: version.to_string(),
        last_beta,
    })
}

/// The full SHA of `reference`, or `None` when it names no commit.
fn resolve(root: &Path, reference: &str) -> Option<String> {
    git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{reference}^{{commit}}"),
        ],
    )
    .ok()
    .map(|s| s.trim().to_owned())
}

/// `git merge-base --is-ancestor`: exit 0 is yes, 1 is no, anything else an error.
pub(crate) fn is_ancestor(root: &Path, a: &str, b: &str) -> Result<bool> {
    let status = Command::new("git")
        .current_dir(root)
        .args(["merge-base", "--is-ancestor", a, b])
        .status()
        .context("running git merge-base")?;
    match status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => bail!("git merge-base --is-ancestor {a} {b} failed"),
    }
}

/// The beta tags of `version`, highest first.
pub(crate) fn betas_of(root: &Path, version: &Version) -> Result<Vec<Version>> {
    let tags = git(root, &["tag", "--list", &format!("v{version}-beta.*")])?;
    let mut betas: Vec<Version> = tags
        .lines()
        .filter_map(|t| Version::from_tag(t.trim()).ok())
        .filter(|v| v.plain() == *version && matches!(v.stage, Stage::Beta(_)))
        .collect();
    betas.sort_by(|a, b| b.cmp(a));
    Ok(betas)
}

/// The fragments in `changes/` at `commit`, by path.
pub(crate) fn fragments_at(root: &Path, commit: &str) -> Result<Vec<String>> {
    let listing = git(
        root,
        &[
            "ls-tree",
            "-r",
            "-z",
            "--name-only",
            commit,
            "--",
            "changes/",
        ],
    )?;
    Ok(listing
        .split('\0')
        .filter(|p| is_fragment(p))
        .map(str::to_owned)
        .collect())
}

#[cfg(test)]
#[path = "verify_tag_tests.rs"]
mod tests;
