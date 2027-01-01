//! The relay a release needs (NXS-445): the exact `ncdb-relay` version its `Cargo.lock` pins and
//! the wire protocol that version speaks. Every beta and stable entry of
//! `release-notes/index.json` carries it as
//! `"relay": {"ncdb_relay": "<version>", "protocol": <n>}`, so that a consumer who hosts the relay
//! (manufakt.io) can check its pin against it.

use anyhow::{bail, Context, Result};
use serde::Serialize;

/// The wire protocol each ncdb-relay version speaks, checked by hand in the crates: the relay's
/// `ncdb_relay::wire::VERSIONS` and the member's `sync::wire::VERSIONS` in nocentraldb, which
/// nocentraldb keeps crate-private. xtask cannot read either at a tag's version, so this table
/// says it. A row stays when the pin moves on, for the older lines' tags; a `Cargo.lock` that
/// pins a version without a row is refused, and `the_pinned_ncdb_relay_has_a_checked_protocol`
/// fails until someone checks the new version and adds its row.
pub const PROTOCOLS: &[(&str, u64)] = &[
    ("0.5.0-beta.1", 1),
    ("0.5.0-beta.2", 1),
    ("0.6.0-beta.1", 1),
    ("0.6.0-beta.2", 1),
    ("0.6.0-beta.3", 1),
    ("0.6.0-beta.4", 1),
    ("0.7.0-alpha.15", 1),
    ("0.7.0-alpha.16", 1),
    ("0.7.0-beta.1", 1),
    ("0.7.0-beta.3", 1),
    ("0.7.0-beta.4", 1),
    ("0.7.0-beta.5", 1),
    ("0.7.0-beta.6", 1),
];

/// The relay a release needs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Relay {
    pub ncdb_relay: String,
    pub protocol: u64,
}

/// The relay the `Cargo.lock` text `lock` pins: its one registry `ncdb-relay` package, and the
/// protocol [`PROTOCOLS`] gives that version.
pub fn from_lock(lock: &str) -> Result<Relay> {
    let doc: toml_edit::DocumentMut = lock.parse().context("Cargo.lock does not parse")?;
    let versions: Vec<&str> = doc
        .get("package")
        .and_then(|p| p.as_array_of_tables())
        .into_iter()
        .flat_map(|packages| packages.iter())
        .filter(|p| p.get("name").and_then(|n| n.as_str()) == Some("ncdb-relay"))
        .filter_map(|p| {
            let source = p.get("source").and_then(|s| s.as_str())?;
            tag_of(source).or_else(|| p.get("version").and_then(|v| v.as_str()))
        })
        .collect();
    let version = match versions.as_slice() {
        [] => bail!("Cargo.lock pins no ncdb-relay"),
        [one] => *one,
        many => bail!(
            "Cargo.lock pins more than one ncdb-relay ({}), and a release needs one",
            many.join(", ")
        ),
    };
    let protocol = PROTOCOLS
        .iter()
        .find(|(v, _)| *v == version)
        .map(|(_, p)| *p)
        .with_context(|| {
            format!(
                "no protocol is known for ncdb-relay {version}: check the wire protocol it speaks \
                 and add its row to PROTOCOLS in xtask/src/relay.rs"
            )
        })?;
    Ok(Relay {
        ncdb_relay: version.to_owned(),
        protocol,
    })
}

/// The version a release tag of a git source names, without its `v`: every alpha of a line built
/// from git has the same crate version (`0.7.0`), so the tag tells them apart.
fn tag_of(source: &str) -> Option<&str> {
    let tag = source.strip_prefix("git+")?.split_once("?tag=v")?.1;
    Some(tag.split(['#', '&']).next().unwrap_or(tag))
}

/// The `relay` field of an index entry: an object with exactly a non-empty `ncdb_relay` string
/// and a `protocol` of at least 1.
pub fn from_json(raw: &serde_json::Value) -> Result<Relay> {
    let object = raw.as_object().context("relay is not an object")?;
    if let Some(other) = object
        .keys()
        .find(|k| !["ncdb_relay", "protocol"].contains(&k.as_str()))
    {
        bail!("relay has a field {other:?} besides ncdb_relay and protocol");
    }
    let ncdb_relay = object
        .get("ncdb_relay")
        .and_then(|v| v.as_str())
        .filter(|v| !v.is_empty())
        .context("relay has no ncdb_relay version")?;
    let protocol = object
        .get("protocol")
        .and_then(|v| v.as_u64())
        .filter(|p| *p >= 1)
        .context("relay has no protocol of at least 1")?;
    Ok(Relay {
        ncdb_relay: ncdb_relay.to_owned(),
        protocol,
    })
}

#[cfg(test)]
#[path = "relay_tests.rs"]
mod tests;
