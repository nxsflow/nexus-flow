//! The snapshot `cargo xtask linear-export` writes (NXS-427), as the import reads it.

use std::fmt;
use std::path::Path;

use serde::Deserialize;

/// What the snapshot's `format` says.
pub const FORMAT: &str = "nexus-flow linear snapshot";
/// The version the import reads.
pub const VERSION: u32 = 1;

/// A team's issues.
#[derive(Debug, Clone, Deserialize)]
pub struct Snapshot {
    pub format: String,
    pub version: u32,
    pub exported_at: String,
    /// The Linear workspace's URL key.
    pub workspace: String,
    pub team: Team,
    pub issues: Vec<Issue>,
}

/// The team the snapshot holds.
#[derive(Debug, Clone, Deserialize)]
pub struct Team {
    pub key: String,
    pub name: String,
}

/// One issue.
#[derive(Debug, Clone, Deserialize)]
pub struct Issue {
    pub id: String,
    pub identifier: String,
    pub number: u64,
    pub url: String,
    pub title: String,
    pub description: Option<String>,
    /// 0 none, 1 urgent, 2 high, 3 medium, 4 low.
    pub priority: u8,
    pub state: State,
    pub labels: Vec<String>,
    pub project: Option<String>,
    pub parent: Option<String>,
    pub assignee: Option<String>,
    pub creator: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
    pub canceled_at: Option<String>,
    pub due_date: Option<String>,
    pub relations: Vec<Relation>,
    pub comments: Vec<Comment>,
}

/// An issue's workflow state.
#[derive(Debug, Clone, Deserialize)]
pub struct State {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
}

/// A relation from the issue that holds it.
#[derive(Debug, Clone, Deserialize)]
pub struct Relation {
    #[serde(rename = "type")]
    pub kind: String,
    pub related: String,
}

/// A comment.
#[derive(Debug, Clone, Deserialize)]
pub struct Comment {
    pub id: String,
    pub parent: Option<String>,
    pub author: Option<String>,
    pub created_at: String,
    pub body: String,
}

/// Why a snapshot could not be read (`snapshot_invalid`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotError {
    pub message: String,
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the Linear snapshot cannot be read: {}", self.message)
    }
}

impl std::error::Error for SnapshotError {}

/// Reads the snapshot at `path`.
pub fn read(path: &Path) -> Result<Snapshot, SnapshotError> {
    let text = std::fs::read_to_string(path).map_err(|e| SnapshotError {
        message: format!("{}: {e}", path.display()),
    })?;
    parse(&text)
}

/// Reads a snapshot from `text`, refusing another format or version.
pub fn parse(_text: &str) -> Result<Snapshot, SnapshotError> {
    todo!()
}
