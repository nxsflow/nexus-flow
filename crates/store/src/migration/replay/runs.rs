//! The runs of a workspace (RFC 0008, "The migration run"): what a second run looks up through
//! `byWorkspace`, and how a run ends.

use super::ReplayError;
use crate::opened::Opened;

/// A run as the space holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredRun {
    /// Its object id.
    pub id: String,
    pub workspace: String,
    pub replica: String,
    pub member: String,
    pub started_at: String,
    pub state: String,
    pub ops: i64,
    pub last: Option<i64>,
    pub report: Option<String>,
}

/// The runs of the workspace `workspace`, oldest first.
pub async fn runs(_opened: &Opened, _workspace: &str) -> Result<Vec<StoredRun>, ReplayError> {
    unimplemented!("NXS-186")
}

/// Sets the run `run`'s `state`, and its `endedAt` and `report` when given.
pub async fn end_run(
    _opened: &Opened,
    _run: &str,
    _state: &str,
    _ended_at: &str,
    _report: Option<&str>,
) -> Result<(), ReplayError> {
    unimplemented!("NXS-186")
}
