//! `nxs migrate --from-linear <snapshot> --tag <tag>` (NXS-427): the dry run and the import.

use std::fmt;
use std::path::PathBuf;

use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::opened::Opened;
use nexus_flow_store::space::DeviceKeys;

use super::report::ImportReport;

/// What the command runs with.
#[derive(Debug, Clone)]
pub struct LinearCommand {
    /// The folder it runs in, in the repository whose space the tickets are imported into.
    pub dir: PathBuf,
    pub data: DataDir,
    pub keys: DeviceKeys,
    /// The snapshot `cargo xtask linear-export` wrote.
    pub snapshot: PathBuf,
    /// `--tag`: the tag the keys are minted with.
    pub tag: String,
}

/// Why the command refused, or did not finish.
#[derive(Debug)]
pub enum LinearCommandError {
    Todo,
}

impl LinearCommandError {
    /// The refusal's code.
    pub fn code(&self) -> Option<&'static str> {
        None
    }
}

impl fmt::Display for LinearCommandError {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Ok(())
    }
}

impl std::error::Error for LinearCommandError {}

/// Reports what the import would write, read through `device`, and writes nothing.
pub async fn check(
    _command: &LinearCommand,
    _device: &Opened,
) -> Result<ImportReport, LinearCommandError> {
    todo!()
}

/// Imports the snapshot and reports what it wrote.
pub async fn import(_command: &LinearCommand) -> Result<ImportReport, LinearCommandError> {
    todo!()
}
