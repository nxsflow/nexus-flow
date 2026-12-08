//! Versions with their stage (NXS-356): `X.Y.Z-alpha.N`, `X.Y.Z-beta.N` and `X.Y.Z`, as the tags
//! `v…` carry them. The committed manifests hold only the plain `X.Y.Z` ([`crate::version`]); CI
//! writes the full version from the tag into its build checkout (`cargo xtask set-version`), and
//! `cargo xtask next-version` computes the next alpha or beta.

use std::cmp::Ordering;
use std::fmt;

use anyhow::Result;

use crate::fragments::Kind;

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
    pub fn parse(_s: &str) -> Result<Self> {
        todo!()
    }

    /// Parse a tag `v<version>`.
    pub fn from_tag(_tag: &str) -> Result<Self> {
        todo!()
    }

    /// The same `X.Y.Z` without a stage.
    pub fn plain(self) -> Self {
        todo!()
    }

    /// The release after this one for the types of the fragments present: `breaking` raises the
    /// minor before 1.0 and the major from 1.0 on, `feature` the minor, anything else (or none)
    /// the patch.
    pub fn bump_for(self, _kinds: &[Kind]) -> Self {
        todo!()
    }
}

impl Ord for Version {
    fn cmp(&self, _other: &Self) -> Ordering {
        todo!()
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

#[cfg(test)]
#[path = "release_version_tests.rs"]
mod tests;
