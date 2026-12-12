//! `cargo xtask linear-export` (NXS-427): reads one Linear team read-only through Linear's GraphQL
//! API and writes it as one snapshot, the file `nxs migrate --from-linear` imports.

use anyhow::Result;
use serde::{Deserialize, Serialize};

/// What the snapshot's `format` says.
pub const FORMAT: &str = "nexus-flow linear snapshot";
/// The snapshot's version.
pub const VERSION: u32 = 1;

/// A team's issues, as the import reads them.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub format: String,
    pub version: u32,
    pub exported_at: String,
    pub workspace: String,
    pub team: Team,
    pub issues: Vec<Issue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Team {
    pub key: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Issue {
    pub identifier: String,
    pub comments: Vec<Comment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comment {
    pub parent: Option<String>,
    pub author: Option<String>,
}

/// How the export reaches Linear's GraphQL endpoint.
pub trait Transport {
    fn post(&mut self, body: &str) -> Result<String>;
}

/// The transport through curl.
pub struct CurlTransport;

impl CurlTransport {
    pub fn from_env() -> CurlTransport {
        CurlTransport
    }
}

impl Transport for CurlTransport {
    fn post(&mut self, _body: &str) -> Result<String> {
        todo!()
    }
}

/// Reads the team `team` through `transport`.
pub fn export(_transport: &mut impl Transport, _team: &str, _exported_at: &str) -> Result<Snapshot> {
    todo!()
}
