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

use anyhow::Result;
use serde::Serialize;

use crate::release_version::Version;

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
}

/// The answer, printed as JSON with `--json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Answer {
    /// `true` when no alpha follows; then only `reason`, `previous` and `fragments` are set.
    pub skip: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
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

/// Compute the next tag of `opts.head` in the repository at `root`.
pub fn compute(_root: &Path, _opts: &Opts) -> Result<Answer> {
    todo!()
}

#[allow(dead_code)]
fn _uses(_: Version) {}

#[cfg(test)]
#[path = "next_version_tests.rs"]
mod tests;
