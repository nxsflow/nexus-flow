//! The relay a release needs (NXS-445): the exact `ncdb-relay` version its `Cargo.lock` pins and
//! the wire protocol that version speaks. Every beta and stable entry of
//! `release-notes/index.json` carries it as
//! `"relay": {"ncdb_relay": "<version>", "protocol": <n>}`, so that a consumer who hosts the relay
//! (manufakt.io) can check its pin against it.

use anyhow::Result;
use serde::Serialize;

/// The relay a release needs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Relay {
    pub ncdb_relay: String,
    pub protocol: u64,
}

/// The relay the `Cargo.lock` text `lock` pins.
pub fn from_lock(_lock: &str) -> Result<Relay> {
    anyhow::bail!("not built yet")
}

#[cfg(test)]
#[path = "relay_tests.rs"]
mod tests;
