//! The release index, `release-notes/index.json` (NXS-359): one entry per published beta and
//! stable, in the shape `cargo xtask next-version` reads (NXS-356):
//!
//! ```json
//! {"releases": [
//!   {"version": "0.700.0-beta.1", "stage": "beta", "tag": "v0.700.0-beta.1", "date": "2027-01-11"},
//!   {"version": "0.700.0", "stage": "release", "tag": "v0.700.0", "date": "2027-01-25"}
//! ]}
//! ```
//!
//! `stage` is `beta` for a `X.Y.Z-beta.N` and `release` for a stable `X.Y.Z`; `tag` is `v` and
//! the version. The notes of every entry are `release-notes/X.Y.Z.md`, one file per version from
//! its first beta to its stable.

use anyhow::Result;

use crate::release_version::Version;

/// The ring an entry was published on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ring {
    Beta,
    Stable,
}

/// One published beta or stable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub version: Version,
    pub ring: Ring,
    pub date: String,
}

/// Parse the index and check every entry.
pub fn parse(_text: &str) -> Result<Vec<Entry>> {
    anyhow::bail!("not built yet")
}

/// The newest entry of `ring` older than `before`: the previous release of that ring.
pub fn previous(_entries: &[Entry], _ring: Ring, _before: Version) -> Option<Version> {
    None
}

#[cfg(test)]
#[path = "release_index_tests.rs"]
mod tests;
