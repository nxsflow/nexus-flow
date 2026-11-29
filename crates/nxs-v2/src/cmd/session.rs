//! `nxs session start` and `nxs session end`.

use std::path::Path;

use clap::Subcommand;
use nexus_flow_seam::{DataDirError, Options};
use serde::Serialize;

use crate::error::{CliError, Kind};
use crate::output::Render;

/// The verbs of `nxs session`.
#[derive(Debug, Subcommand)]
pub enum SessionCommand {
    /// Start a role session's member and print its invitation for pm to add.
    Start,
    /// End the session NXS_SESSION names, and delete its database and keys.
    End,
}

/// What `nxs session` prints.
#[derive(Debug, Serialize)]
pub struct Printed {}

impl Render for Printed {
    fn markdown(&self) -> String {
        String::new()
    }
}

/// Runs `nxs session` in `dir`.
pub fn run(
    _dir: &Path,
    _options: impl FnOnce() -> Result<Options, DataDirError>,
    _command: SessionCommand,
) -> Result<Printed, CliError> {
    Err(CliError {
        kind: Kind::Io,
        msg: "not built".to_owned(),
    })
}
