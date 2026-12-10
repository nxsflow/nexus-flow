//! `nxs goal show <goal>` (RFC 0005, "Public surfaces this RFC brings"), through the seam's
//! `Engine::goal`: the goal, by key or object id, with this repository's tickets that serve it.

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{DataDirError, Options};

use super::record::Record;
use crate::block_on::block_on;
use crate::error::CliError;

/// The arguments of `nxs goal show`.
#[derive(Debug, Args)]
pub struct ShowArgs {
    /// The goal, by key or object id.
    #[arg(value_name = "goal")]
    goal: String,
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ShowArgs,
) -> Result<Record, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    Ok(block_on(engine.goal(&args.goal))?.into())
}
