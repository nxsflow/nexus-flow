//! `cargo xtask next-version [--beta] [--json] [--head <ref>] [--index <file>]` (NXS-356): the
//! next alpha (or beta) tag of a commit, as NoCentralDB's `docs/release-management.md`,
//! "Versioning", computes it. It commits and tags nothing, and reads every file as it stands at
//! `<head>`, never from the working tree, so its answer depends on that commit and the
//! repository's tags only.
//!
//! - **The last release** is the highest entry with `"stage": "release"` in the release index
//!   (`release-notes/index.json`, `{"releases": [{"version": "X.Y.Z", "stage": "release", …}]}`)
//!   at `<head>`; never the existence of a `vX.Y.Z` tag. Without the file there is none.
//! - **The previous tag** is the nearest `v*-alpha.*` (or `v*-beta.*`) tag reachable from
//!   `<head>`; the fragments of the alpha are the `changes/*.md` added since it, or every
//!   fragment present when there is none.
//! - **Skip.** An alpha whose fragments are all `internal`, or that has none, is skipped. A beta
//!   is never skipped: pm sets it deliberately.
//! - **The target** is the higher of the workspace version (`[workspace.package] version`, a
//!   plain `X.Y.Z`) and the last release bumped for the types of every fragment present
//!   ([`Version::bump_for`]); without a last release it is the workspace version.
//! - **N** is one above the highest `N` among the tags `v<target>-alpha.N` (or `-beta.N`) on
//!   any branch; a gap after a failed run does no harm.
//!
//! Every fragment present must pass the schema, the workspace version must be plain, and the
//! index must parse; any of these failing is an error naming the file, never a guess.

use std::path::Path;
use std::process::Command;

use anyhow::{bail, Context, Result};
use serde::Serialize;

use crate::alpha_notes;
use crate::fragments::{self, Kind};
use crate::release_version::{self, Version};

/// Which stage to compute the next tag of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Alpha,
    Beta,
}

/// What [`compute`] reads.
#[derive(Clone, Debug)]
pub struct Opts {
    pub stage: Stage,
    /// The commit to compute for, such as `HEAD`.
    pub head: String,
    /// The release index, relative to the repository root.
    pub index: String,
    /// The alpha a dry run of alpha.yml builds (NXS-429): never skipped, so the dry run proves the
    /// pipeline on any commit. Where a real alpha would be skipped, the answer says why in
    /// `real_alpha_skip`.
    pub dry_run: bool,
}

/// The answer, printed as JSON with `--json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Answer {
    /// `true` when no alpha follows; then only `reason`, `previous` and `fragments` are set.
    /// A dry run is never skipped.
    pub skip: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// In a dry run, why a real alpha of the head would be skipped; the dry run's alpha follows
    /// all the same.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub real_alpha_skip: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// The nearest tag of the same stage reachable from the head.
    pub previous: Option<String>,
    pub last_release: Option<String>,
    /// The fragments added since `previous`, or every fragment present when there is none.
    pub fragments: Vec<String>,
}

impl Stage {
    fn name(self) -> &'static str {
        match self {
            Stage::Alpha => "alpha",
            Stage::Beta => "beta",
        }
    }
}

/// Compute the next tag of `opts.head` in the repository at `root`.
pub fn compute(root: &Path, opts: &Opts) -> Result<Answer> {
    let head = &opts.head;
    git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{head}^{{commit}}"),
        ],
    )
    .with_context(|| format!("{head} is not a commit"))?;

    let present = present_fragments(root, head)?;
    let workspace = workspace_version(root, head)?;
    let last_release = last_release(root, head, &opts.index)?;

    let stage = opts.stage.name();
    let previous = nearest_tag(root, &format!("v*-{stage}.*"), head)?;
    let added: Vec<&(String, Kind)> = match &previous {
        None => present.iter().collect(),
        Some(previous) => {
            let added = added_paths(root, previous, head)?;
            present.iter().filter(|(p, _)| added.contains(p)).collect()
        }
    };
    let fragments: Vec<String> = added.iter().map(|(p, _)| p.clone()).collect();

    let mut real_alpha_skip = None;
    if opts.stage == Stage::Alpha && added.iter().all(|(_, k)| *k == Kind::Internal) {
        let since = previous.as_deref().unwrap_or("the start of the history");
        let reason = format!("no fragment other than internal since {since}");
        if opts.dry_run {
            real_alpha_skip = Some(reason);
        } else {
            return Ok(Answer {
                skip: true,
                reason: Some(reason),
                real_alpha_skip: None,
                target: None,
                n: None,
                version: None,
                tag: None,
                previous,
                last_release: last_release.map(|v| v.to_string()),
                fragments,
            });
        }
    }

    let target = match last_release {
        None => workspace,
        Some(released) => {
            let kinds: Vec<Kind> = present.iter().map(|(_, k)| *k).collect();
            released.bump_for(&kinds).max(workspace)
        }
    };
    let n = 1 + highest_number(root, opts.stage, &target)?;
    let version = format!("{target}-{stage}.{n}");
    Ok(Answer {
        skip: false,
        reason: None,
        real_alpha_skip,
        target: Some(target.to_string()),
        n: Some(n),
        tag: Some(format!("v{version}")),
        version: Some(version),
        previous,
        last_release: last_release.map(|v| v.to_string()),
        fragments,
    })
}

/// The raw notes of the next alpha of `opts.head` (NXS-358), from its fragments as they stand
/// there. A beta's notes are curated, not raw, and a skipped alpha has none: both are errors. A
/// dry run's alpha is never skipped, so it always has notes.
pub fn notes(root: &Path, opts: &Opts) -> Result<String> {
    if opts.stage != Stage::Alpha {
        bail!("raw notes are only an alpha's: a beta's notes are curated");
    }
    let answer = compute(root, opts)?;
    if answer.skip {
        bail!(
            "no alpha follows: {}",
            answer.reason.as_deref().unwrap_or_default()
        );
    }
    let mut parsed = Vec::new();
    for path in &answer.fragments {
        let text = git(root, &["show", &format!("{}:{path}", opts.head)])?;
        parsed.push(fragments::parse(&text).with_context(|| format!("malformed fragment {path}"))?);
    }
    Ok(alpha_notes::render(answer.previous.as_deref(), &parsed))
}

/// Every fragment in `changes/` at `head`, sorted by path, with its type. Every one must pass
/// the schema.
fn present_fragments(root: &Path, head: &str) -> Result<Vec<(String, Kind)>> {
    let listing = git(root, &["ls-tree", "-z", head, "--", "changes/"])?;
    let mut found = Vec::new();
    for entry in listing.split('\0').filter(|e| !e.is_empty()) {
        // `<mode> <type> <object>\t<path>`
        let (meta, path) = entry
            .split_once('\t')
            .with_context(|| format!("unexpected git ls-tree line {entry:?}"))?;
        if !meta.contains(" blob ") || !is_fragment(path) {
            continue;
        }
        let text = git(root, &["show", &format!("{head}:{path}")])?;
        let fragment =
            fragments::parse(&text).with_context(|| format!("malformed fragment {path}"))?;
        found.push((path.to_owned(), fragment.kind));
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found)
}

pub(crate) fn is_fragment(path: &str) -> bool {
    path.strip_prefix("changes/")
        .is_some_and(|name| !name.contains('/') && name.ends_with(".md") && name != "README.md")
}

/// `[workspace.package] version` of `Cargo.toml` at `head`, which must be a plain `X.Y.Z`.
pub(crate) fn workspace_version(root: &Path, head: &str) -> Result<Version> {
    let text = git(root, &["show", &format!("{head}:Cargo.toml")])
        .with_context(|| format!("Cargo.toml: missing at {head}"))?;
    let doc: toml_edit::DocumentMut = text.parse().context("Cargo.toml: does not parse")?;
    let version = doc
        .get("workspace")
        .and_then(|w| w.get("package"))
        .and_then(|p| p.get("version"))
        .and_then(|v| v.as_str())
        .context("Cargo.toml: no [workspace.package] version")?;
    let parsed =
        Version::parse(version).with_context(|| format!("Cargo.toml: version {version:?}"))?;
    if parsed.stage != release_version::Stage::Release {
        bail!(
            "Cargo.toml: [workspace.package] version {version:?} is not X.Y.Z: committed manifests \
             never carry a stage suffix"
        );
    }
    Ok(parsed)
}

/// The highest release in the index at `head`; `None` without the file.
fn last_release(root: &Path, head: &str, index: &str) -> Result<Option<Version>> {
    let listed = git(root, &["ls-tree", "--name-only", head, "--", index])?;
    if listed.trim().is_empty() {
        return Ok(None);
    }
    let text = git(root, &["show", &format!("{head}:{index}")])?;
    let parse = || -> Result<Option<Version>> {
        let doc: serde_json::Value = serde_json::from_str(&text).context("does not parse")?;
        let releases = doc
            .get("releases")
            .and_then(|r| r.as_array())
            .context("has no \"releases\" list")?;
        let mut best: Option<Version> = None;
        for entry in releases {
            if entry.get("stage").and_then(|s| s.as_str()) != Some("release") {
                continue;
            }
            let raw = entry
                .get("version")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let version = Version::parse(raw)
                .ok()
                .filter(|v| v.stage == release_version::Stage::Release)
                .with_context(|| format!("release entry version {raw:?} is not X.Y.Z"))?;
            best = best.max(Some(version));
        }
        Ok(best)
    };
    parse().with_context(|| index.to_owned())
}

/// The nearest tag matching `pattern` reachable from `head`, or `None`.
fn nearest_tag(root: &Path, pattern: &str, head: &str) -> Result<Option<String>> {
    let out = Command::new("git")
        .current_dir(root)
        .args([
            "describe",
            "--tags",
            "--abbrev=0",
            &format!("--match={pattern}"),
            head,
        ])
        .output()
        .context("running git describe")?;
    if out.status.success() {
        return Ok(Some(String::from_utf8_lossy(&out.stdout).trim().to_owned()));
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    if stderr.contains("No names found") || stderr.contains("No tags can describe") {
        return Ok(None);
    }
    bail!("git describe {head} failed: {}", stderr.trim())
}

/// The fragment paths added between `from` and `to`; a rename is not an addition.
pub(crate) fn added_paths(root: &Path, from: &str, to: &str) -> Result<Vec<String>> {
    let out = git(
        root,
        &[
            "diff",
            "-z",
            "--name-only",
            "--find-renames",
            "--diff-filter=A",
            from,
            to,
            "--",
            "changes/",
        ],
    )?;
    Ok(out
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect())
}

/// The highest `N` among the tags `v<target>-<stage>.N`, or 0.
pub(crate) fn highest_number(root: &Path, stage: Stage, target: &Version) -> Result<u64> {
    let pattern = format!("v{target}-{}.*", stage.name());
    let tags = git(root, &["tag", "--list", &pattern])?;
    Ok(tags
        .lines()
        .filter_map(|t| Version::from_tag(t.trim()).ok())
        .filter(|v| v.plain() == *target)
        .filter_map(|v| match (stage, v.stage) {
            (Stage::Alpha, release_version::Stage::Alpha(n)) => Some(n),
            (Stage::Beta, release_version::Stage::Beta(n)) => Some(n),
            _ => None,
        })
        .max()
        .unwrap_or(0))
}

/// Run git in `root` and return its stdout; a failure is an error with git's message.
pub(crate) fn git(root: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .with_context(|| format!("running git {}", args.join(" ")))?;
    if !out.status.success() {
        bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
#[path = "next_version_tests.rs"]
mod tests;
