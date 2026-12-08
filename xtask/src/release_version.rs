//! Versions with their stage (NXS-356): `X.Y.Z-alpha.N`, `X.Y.Z-beta.N` and `X.Y.Z`, as the tags
//! `v…` carry them. The committed manifests hold only the plain `X.Y.Z` ([`crate::version`]); CI
//! writes the full version from the tag into its build checkout (`cargo xtask set-version`), and
//! `cargo xtask next-version` computes the next alpha or beta.

use std::cmp::Ordering;
use std::fmt;

use anyhow::{bail, Context, Result};

use crate::fragments::Kind;
use crate::version::semver_components;

/// The stage of a version: an alpha or beta with its number, or the release itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Alpha(u64),
    Beta(u64),
    Release,
}

/// A version with its stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub stage: Stage,
}

impl Version {
    /// Parse `X.Y.Z`, `X.Y.Z-alpha.N` or `X.Y.Z-beta.N`; any other shape is an error.
    pub fn parse(s: &str) -> Result<Self> {
        let (plain, stage) = match s.split_once('-') {
            None => (s, Stage::Release),
            Some((plain, suffix)) => {
                let (name, n) = suffix
                    .split_once('.')
                    .with_context(|| format!("not X.Y.Z, X.Y.Z-alpha.N or X.Y.Z-beta.N: {s:?}"))?;
                let n = stage_number(n)
                    .with_context(|| format!("stage number of {s:?} is not a number from 1"))?;
                let stage = match name {
                    "alpha" => Stage::Alpha(n),
                    "beta" => Stage::Beta(n),
                    _ => bail!("not X.Y.Z, X.Y.Z-alpha.N or X.Y.Z-beta.N: {s:?}"),
                };
                (plain, stage)
            }
        };
        let (major, minor, patch) = semver_components(plain)
            .with_context(|| format!("not X.Y.Z, X.Y.Z-alpha.N or X.Y.Z-beta.N: {s:?}"))?;
        Ok(Version {
            major,
            minor,
            patch,
            stage,
        })
    }

    /// Parse a tag `v<version>`.
    pub fn from_tag(tag: &str) -> Result<Self> {
        let version = tag
            .strip_prefix('v')
            .with_context(|| format!("tag {tag:?} does not start with `v`"))?;
        Version::parse(version).with_context(|| format!("tag {tag:?} is not v<version>"))
    }

    /// The same `X.Y.Z` without a stage.
    pub fn plain(self) -> Self {
        Version {
            stage: Stage::Release,
            ..self
        }
    }

    /// The release after this one for the types of the fragments present: `breaking` raises the
    /// minor before 1.0 and the major from 1.0 on, `feature` the minor, anything else (or none)
    /// the patch.
    pub fn bump_for(self, kinds: &[Kind]) -> Self {
        let Version {
            major,
            minor,
            patch,
            ..
        } = self;
        let (major, minor, patch) = if kinds.contains(&Kind::Breaking) && major >= 1 {
            (major + 1, 0, 0)
        } else if kinds.contains(&Kind::Breaking) || kinds.contains(&Kind::Feature) {
            (major, minor + 1, 0)
        } else {
            (major, minor, patch + 1)
        };
        Version {
            major,
            minor,
            patch,
            stage: Stage::Release,
        }
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        // Within one X.Y.Z, the alphas come first, then the betas, then the release.
        let rank = |s: Stage| match s {
            Stage::Alpha(n) => (0, n),
            Stage::Beta(n) => (1, n),
            Stage::Release => (2, 0),
        };
        (self.major, self.minor, self.patch, rank(self.stage)).cmp(&(
            other.major,
            other.minor,
            other.patch,
            rank(other.stage),
        ))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        match self.stage {
            Stage::Alpha(n) => write!(f, "-alpha.{n}"),
            Stage::Beta(n) => write!(f, "-beta.{n}"),
            Stage::Release => Ok(()),
        }
    }
}

/// A stage number: digits without a leading zero, from 1.
fn stage_number(s: &str) -> Option<u64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) || s.starts_with('0') {
        return None;
    }
    s.parse().ok()
}

#[cfg(test)]
#[path = "release_version_tests.rs"]
mod tests;
