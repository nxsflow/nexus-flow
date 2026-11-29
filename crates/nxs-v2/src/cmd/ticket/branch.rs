//! `nxs ticket branch <key>` (RFC 0002, "Ticket ids"), through the seam's
//! `Engine::ticket_branch`: prints the ticket's branch name, the key, a hyphen, and a slug of the
//! title of at most 40 characters. JSON prints it as one JSON string, `--md` alone on its line.

use std::path::Path;

use clap::Args;
use nexus_flow_seam::{DataDirError, Engine, Options};
use serde::Serialize;

use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::Render;

/// The arguments of `nxs ticket branch`.
#[derive(Debug, Args)]
pub struct BranchArgs {
    /// The ticket's key, such as ka.42, or its object id.
    key: String,
}

/// A ticket's branch name, as `nxs ticket branch` prints it.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct Branch(String);

impl Render for Branch {
    fn markdown(&self) -> String {
        format!("{}\n", self.0)
    }
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: BranchArgs,
) -> Result<Branch, CliError> {
    let engine = block_on(Engine::open_with(dir, options()?))?;
    Ok(Branch(block_on(engine.ticket_branch(&args.key))?))
}
