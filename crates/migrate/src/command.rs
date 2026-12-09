//! `nxs migrate` (RFC 0008, "The command"): moves, checks or undoes, and reports.

use std::fmt;
use std::path::PathBuf;

use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::opened::Opened;
use nexus_flow_store::space::DeviceKeys;

use crate::report::probes::Surroundings;
use crate::report::MigrationReport;

/// What the command runs with.
#[derive(Debug, Clone)]
pub struct Command {
    /// The folder it runs in, in the repository whose space the workspace moves into.
    pub dir: PathBuf,
    pub data: DataDir,
    pub keys: DeviceKeys,
    /// `--from`: a v1 workspace other than the repository's own `.nxs/`.
    pub from: Option<PathBuf>,
    /// The time it runs, RFC 3339.
    pub now: String,
    /// The binary that runs it, `nxs <version>`.
    pub by: String,
    pub around: Surroundings,
}

/// Why the command refused, or did not finish.
#[derive(Debug)]
pub enum CommandError {
    NotAdmin,
    /// The repository holds decision files and no v1 workspace.
    DecisionFilesOnly,
}

impl CommandError {
    /// The refusal's code, for a refusal RFC 0008 names.
    pub fn code(&self) -> Option<&'static str> {
        None
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for CommandError {}

/// `nxs migrate`.
pub async fn migrate(command: &Command) -> Result<MigrationReport, CommandError> {
    let _ = command;
    Err(CommandError::NotAdmin)
}

/// `nxs migrate --check`, through the device's database `device`.
pub async fn check(command: &Command, device: &Opened) -> Result<MigrationReport, CommandError> {
    let _ = (command, device);
    Err(CommandError::NotAdmin)
}

/// `nxs migrate --undo`; `decided_by` names who decided it.
pub async fn undo(command: &Command, decided_by: &str) -> Result<MigrationReport, CommandError> {
    let _ = (command, decided_by);
    Err(CommandError::NotAdmin)
}
