//! `nxs migrate [--check] [--from <path>] [--undo]` (RFC 0008, "The command").

use std::path::{Path, PathBuf};

use clap::Args;
use nexus_flow_seam::{DataDirError, Options};

use crate::error::{CliError, Kind};
use crate::output::Render;

/// The flags of `nxs migrate`.
#[derive(Debug, Args)]
pub struct MigrateArgs {
    /// Read everything the move would read, write nothing, and print the report.
    #[arg(long, conflicts_with = "undo")]
    check: bool,
    /// A v1 workspace (a `.nxs/` folder) other than the repository's own.
    #[arg(long, value_name = "path")]
    from: Option<PathBuf>,
    /// Roll the move back on this replica.
    #[arg(long)]
    undo: bool,
}

/// What `nxs migrate` prints.
#[derive(Debug, serde::Serialize)]
pub struct Printed {}

impl Render for Printed {
    fn markdown(&self) -> String {
        String::new()
    }
}

/// Runs `nxs migrate` in `dir`.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: MigrateArgs,
) -> Result<Printed, CliError> {
    let _ = (dir, options, args);
    Err(CliError {
        kind: Kind::Validation,
        msg: "not yet".to_owned(),
    })
}
