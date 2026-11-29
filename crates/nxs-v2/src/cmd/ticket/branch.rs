//! `nxs ticket branch <key>` (RFC 0002, "Ticket ids"), through the seam's
//! `Engine::ticket_branch`: prints the ticket's branch name, the key, a hyphen, and a slug of the
//! title of at most 40 characters. JSON prints a record, `{key, branch}`, with the key as the other
//! ticket commands show it (RFC 0002, "Commands, JSON and the seam"); `--md` prints the name alone
//! on its line.

use std::path::Path;

use clap::Args;
use nexus_flow_seam::{DataDirError, Engine, Options, TicketBranch};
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

/// A ticket's key and branch name, as `nxs ticket branch` prints them.
#[derive(Debug, Serialize)]
pub struct Branch {
    key: String,
    branch: String,
}

impl From<TicketBranch> for Branch {
    fn from(TicketBranch { key, branch }: TicketBranch) -> Branch {
        Branch { key, branch }
    }
}

impl Render for Branch {
    fn markdown(&self) -> String {
        format!("{}\n", self.branch)
    }
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: BranchArgs,
) -> Result<Branch, CliError> {
    let engine = block_on(Engine::open_with(dir, options()?))?;
    Ok(block_on(engine.ticket_branch(&args.key))?.into())
}
