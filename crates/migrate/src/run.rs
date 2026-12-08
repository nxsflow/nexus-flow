//! A run of the move (RFC 0008, "A second run, and a run that stopped"): from the v1 workspace on
//! disk to a verified repository space.

use std::path::PathBuf;

use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::space::DeviceKeys;

use crate::verify::Mismatch as VerifyMismatch;

pub use crate::verify::Mismatch;

/// What a run needs.
#[derive(Debug, Clone)]
pub struct Input {
    /// The repository the move runs in.
    pub repo: PathBuf,
    /// The device's data directory.
    pub data: DataDir,
    pub keys: DeviceKeys,
    /// The v1 workspace, a `.nxs/` folder.
    pub workspace: PathBuf,
    /// The time the run starts, RFC 3339.
    pub now: String,
    /// The binary that runs it: `nxs <version>`.
    pub by: String,
}

/// The state a run reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Complete,
    AlreadyComplete,
}

/// What a run did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Migrated {
    pub state: State,
    /// The run's object id.
    pub run: String,
    pub mismatches: Vec<VerifyMismatch>,
}

/// Why a run did not end complete.
#[derive(Debug)]
pub enum MigrateError {
    VerificationFailed {
        run: String,
        mismatches: Vec<Mismatch>,
    },
    CatchUp {
        run: String,
        ops: Vec<String>,
    },
}

impl MigrateError {
    /// The refusal's code, for a refusal RFC 0008 names.
    pub fn code(&self) -> Option<&'static str> {
        unimplemented!("NXS-186")
    }
}

impl std::fmt::Display for MigrateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for MigrateError {}

/// A run under way, one change at a time.
pub struct Migration {
    run: String,
}

/// What [`Migration::start`] found.
pub enum Started {
    Moving(Migration),
    Done(Migrated),
}

impl Migration {
    /// Plans the run and begins it, or carries on the one that stopped.
    pub async fn start(_input: &Input) -> Result<Started, MigrateError> {
        unimplemented!("NXS-186")
    }

    /// The run's object id.
    pub fn run(&self) -> &str {
        &self.run
    }

    /// Writes the next change; `false` once every change is written.
    pub async fn step(&mut self) -> Result<bool, MigrateError> {
        unimplemented!("NXS-186")
    }
}

/// Moves, carries on, or finds the move complete.
pub async fn migrate(_input: &Input) -> Result<Migrated, MigrateError> {
    unimplemented!("NXS-186")
}
