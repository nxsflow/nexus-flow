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
//! the version. `relay` (NXS-445) is the relay the release needs,
//! `{"ncdb_relay": "0.5.0-beta.2", "protocol": 1}` ([`crate::relay`]); entries indexed before
//! NXS-445 have none. The notes of every entry are `release-notes/X.Y.Z.md`, one file per version from
//! its first beta to its stable.

use anyhow::{bail, Context, Result};

use crate::relay::{self, Relay};
use crate::release_version::{self, Version};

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
    /// The relay it needs (NXS-445); entries indexed before NXS-445 have none.
    pub relay: Option<Relay>,
}

/// Parse the index and check every entry.
pub fn parse(text: &str) -> Result<Vec<Entry>> {
    let doc: serde_json::Value = serde_json::from_str(text).context("does not parse as JSON")?;
    let releases = doc
        .get("releases")
        .and_then(|r| r.as_array())
        .context("has no \"releases\" list")?;
    releases
        .iter()
        .enumerate()
        .map(|(i, raw)| entry(raw).with_context(|| format!("release entry {}", i + 1)))
        .collect()
}

fn entry(raw: &serde_json::Value) -> Result<Entry> {
    let field = |name: &str| -> Result<&str> {
        raw.get(name)
            .and_then(|v| v.as_str())
            .with_context(|| format!("has no \"{name}\""))
    };
    let text = field("version")?;
    let version = Version::parse(text).with_context(|| format!("version {text:?}"))?;
    let ring = match field("stage")? {
        "beta" => Ring::Beta,
        "release" => Ring::Stable,
        other => bail!("stage {other:?} is neither beta nor release: the index lists no alpha"),
    };
    let matches = match ring {
        Ring::Beta => matches!(version.stage, release_version::Stage::Beta(_)),
        Ring::Stable => version.stage == release_version::Stage::Release,
    };
    if !matches {
        bail!("stage {:?} does not match version {text}", field("stage")?);
    }
    let tag = field("tag")?;
    if tag != format!("v{version}") {
        bail!("tag {tag:?} is not v{version}");
    }
    Ok(Entry {
        version,
        ring,
        date: field("date")?.to_owned(),
        relay: raw.get("relay").map(relay::from_json).transpose()?,
    })
}

/// The newest entry of `ring` older than `before`: the previous release of that ring.
pub fn previous(entries: &[Entry], ring: Ring, before: Version) -> Option<Version> {
    entries
        .iter()
        .filter(|e| e.ring == ring && e.version < before)
        .map(|e| e.version)
        .max()
}

#[cfg(test)]
#[path = "release_index_tests.rs"]
mod tests;
