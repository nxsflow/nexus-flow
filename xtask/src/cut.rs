//! `cargo xtask cut X.Y.Z [--from <commit>] [--push]` (NXS-360): cut a release branch, as
//! NoCentralDB's `scripts/release/cut.mjs` does. pm runs it after the owner approved a beta and
//! the notes PR merged. Rules:
//!
//! - **C1** `X.Y.Z` is a plain version; anything else is refused.
//! - **C2** `X.Y.0`, the first cut of a minor: `release/X.Y` exists neither locally nor on the
//!   remote, and is created at `--from` (default `HEAD`), the merge commit of the notes PR.
//! - **C3** `X.Y.Z` with `Z > 0`, a patch: `release/X.Y` exists locally, equals the remote's when
//!   the remote has it, and `--from`, when given, is its head.
//! - **C4** On `release/X.Y`, `cargo xtask version set X.Y.Z` runs (the fragments are checked
//!   first); when that changed anything, one commit `Set the version to X.Y.Z on release/X.Y`
//!   with the `Role:` trailer of whoever cuts, otherwise none (the first cut of a minor: `main`
//!   already says `X.Y.0`).
//! - **C5** The branch is changed in a temporary worktree, never in the checkout the command runs
//!   from: its branch, index and files stay as they were, whatever is in them.
//! - **C6** `--push` pushes `release/X.Y` to the remote; otherwise the push is a next step. A
//!   failure before the commit deletes the branch the cut created, so a second try starts clean.
//! - **C7** The next steps: for `X.Y.0` the PR that raises `main` to `X.(Y+1).0`, with the
//!   `skip-changes` label; pm's beta tag on the branch head.

use std::path::Path;

use anyhow::{bail, Context, Result};

use crate::changes;
use crate::next_version::git;
use crate::release_version::{Stage, Version};
use crate::version;

/// What [`cut`] reads.
#[derive(Clone, Debug)]
pub struct Opts {
    /// The version to cut, `X.Y.Z`.
    pub version: String,
    /// The commit a new `release/X.Y` starts at; for a patch, the branch head if given.
    pub from: Option<String>,
    /// Push the branch to the remote.
    pub push: bool,
    /// The remote, such as `origin`.
    pub remote: String,
    /// The `Role:` trailer of the version commit, such as `pm`.
    pub role: String,
}

/// What [`cut`] did.
#[derive(Clone, Debug)]
pub struct Done {
    /// `release/X.Y`.
    pub branch: String,
    /// The commit the branch stood at before the cut.
    pub start: String,
    /// The cut created the branch.
    pub created: bool,
    /// The cut made the version commit.
    pub committed: bool,
    /// What to do next, to print.
    pub next_steps: String,
}

/// Cut `release/X.Y` for `opts.version` in the repository at `root`.
pub fn cut(root: &Path, opts: &Opts) -> Result<Done> {
    // C1
    let version = Version::parse(&opts.version)
        .ok()
        .filter(|v| v.stage == Stage::Release)
        .with_context(|| format!("{:?} is not X.Y.Z", opts.version))?;
    let branch = format!("release/{}.{}", version.major, version.minor);
    let (start, created) = prepare(root, opts, &version, &branch)?;

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let wt = std::env::temp_dir().join(format!("xtask-cut-{}-{nanos}", std::process::id()));
    let result = set_in_worktree(root, &wt, opts, &branch);
    // C5: the worktree goes whatever happened in it.
    let _ = git(
        root,
        &[
            "worktree",
            "remove",
            "--force",
            wt.to_str().unwrap_or_default(),
        ],
    );
    let committed = match result {
        Ok(committed) => committed,
        Err(e) => {
            if created {
                // C6: a new branch without its version commit is taken back.
                let _ = git(root, &["branch", "-D", &branch]);
            }
            return Err(e);
        }
    };

    if opts.push {
        git(root, &["push", "-q", "-u", &opts.remote, &branch]).with_context(|| {
            if committed {
                format!(
                    "{branch} keeps its version commit locally; push it with git push {} {branch}",
                    opts.remote
                )
            } else {
                format!("pushing {branch}")
            }
        })?;
    }
    Ok(Done {
        next_steps: next_steps(opts, &version, &branch),
        branch,
        start,
        created,
        committed,
    })
}

/// C2, C3: the commit the branch starts at, and whether the cut created the branch.
fn prepare(root: &Path, opts: &Opts, version: &Version, branch: &str) -> Result<(String, bool)> {
    let local = commit_of(root, &format!("refs/heads/{branch}"));
    let remote = on_remote(root, &opts.remote, branch)?;
    if version.patch == 0 {
        if local.is_some() {
            bail!("{branch} already exists locally; a patch of it is X.Y.Z with Z > 0");
        }
        if remote.is_some() {
            bail!(
                "{branch} already exists on {}; a patch of it is X.Y.Z with Z > 0",
                opts.remote
            );
        }
        let from = opts.from.as_deref().unwrap_or("HEAD");
        let start =
            commit_of(root, from).with_context(|| format!("--from {from} is not a commit"))?;
        git(root, &["branch", branch, &start])?;
        return Ok((start, true));
    }
    let local = local.with_context(|| {
        format!(
            "{branch} does not exist locally; fetch it with git fetch {} {branch}:{branch}",
            opts.remote
        )
    })?;
    if remote.as_ref().is_some_and(|r| *r != local) {
        bail!(
            "{branch} differs from {}/{branch}; bring the local branch up to date first",
            opts.remote
        );
    }
    if let Some(from) = &opts.from {
        if commit_of(root, from).as_ref() != Some(&local) {
            bail!("a patch is cut on the head of {branch}, not on {from}");
        }
    }
    Ok((local, false))
}

/// C4 in a worktree of `branch` at `wt`; whether it committed.
fn set_in_worktree(root: &Path, wt: &Path, opts: &Opts, branch: &str) -> Result<bool> {
    let wt_arg = wt.to_str().context("the worktree path is not UTF-8")?;
    git(root, &["worktree", "add", "-q", wt_arg, branch])?;
    changes::before_version_set(wt, &opts.version)?;
    version::set(wt, &opts.version)?;
    if git(wt, &["status", "--porcelain"])?.trim().is_empty() {
        return Ok(false);
    }
    git(wt, &["add", "-A"])?;
    let message = format!(
        "Set the version to {} on {branch}\n\nRole: {}",
        opts.version, opts.role
    );
    git(wt, &["commit", "-q", "-m", &message])?;
    Ok(true)
}

/// The full SHA of `reference`, or `None`.
fn commit_of(root: &Path, reference: &str) -> Option<String> {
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

/// The commit `branch` points at on `remote`, or `None` when the remote has no such branch.
fn on_remote(root: &Path, remote: &str, branch: &str) -> Result<Option<String>> {
    let out = git(
        root,
        &[
            "ls-remote",
            "--heads",
            remote,
            &format!("refs/heads/{branch}"),
        ],
    )?;
    Ok(out
        .split('\t')
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned))
}

/// C7.
fn next_steps(opts: &Opts, version: &Version, branch: &str) -> String {
    let remote = &opts.remote;
    let mut lines = vec![String::new(), "Next steps:".to_owned()];
    if opts.push {
        lines.push(format!("1. {branch} is pushed to {remote}."));
    } else {
        lines.push("1. Push the branch:".to_owned());
        lines.push(format!("   git push {remote} {branch}"));
    }
    if version.patch == 0 {
        let raise = format!("{}.{}.0", version.major, version.minor + 1);
        lines.push(format!(
            "2. Raise main to {raise} in a PR with the skip-changes label, so the alphas on main \
             sort above {branch}:"
        ));
        lines.push(format!(
            "   git switch -c raise-main-to-{raise} origin/main && cargo xtask version set {raise} \
             && git commit -am \"Raise main to {raise} after cutting {branch}\""
        ));
    } else {
        lines.push("2. main needs no raise for a patch release.".to_owned());
    }
    lines.push("3. pm tags the beta on the branch head:".to_owned());
    lines.push(format!(
        "   git tag v{}-beta.1 {branch} && git push {remote} v{}-beta.1",
        opts.version, opts.version
    ));
    lines.join("\n")
}

#[cfg(test)]
#[path = "cut_tests.rs"]
mod tests;
