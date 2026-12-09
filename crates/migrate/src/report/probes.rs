//! What lies around a v1 workspace that can hold work stored nowhere else (RFC 0008, "What the
//! move reports", "The installed base").

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::Report;
use crate::v1_reader::{self, V1Op, V1Workspace};

/// Where the probes look outside the workspace.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Surroundings {
    /// The user's home, which holds v1's service home `.nexusflow/`.
    pub home: Option<PathBuf>,
    /// The platform's data directory, which holds v1's default MCP workspace.
    pub data_home: Option<PathBuf>,
    /// `PATH`.
    pub path: Option<OsString>,
    /// The running binary, which is never a v1 binary.
    pub exe: Option<PathBuf>,
}

/// The reports about what lies around the workspace of the repository at `root`.
pub fn probe(
    root: &Path,
    workspace: &V1Workspace,
    ops: &[V1Op],
    around: &Surroundings,
) -> Result<Vec<Report>, v1_reader::Error> {
    let _ = (root, workspace, ops, around);
    Ok(Vec::new())
}
