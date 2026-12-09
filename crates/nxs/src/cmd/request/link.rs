//! `nxs request link <request> <ticket>` and `nxs request unlink <ticket>` (RFC 0009, "From a
//! request to tickets"), through `Engine::request_link` and `Engine::request_unlink`. Both print
//! the ticket as `nxs ticket show` does, whose `request` names the request it serves or waits for, and in a terminal one
//! line ([`Done`]).

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{DataDirError, Options};

use super::open;
use crate::block_on::block_on;
use crate::cmd::ticket::record::{Done, Verb};
use crate::error::CliError;

/// The arguments of `nxs request link`.
#[derive(Debug, Args)]
pub struct LinkArgs {
    /// The request, by key or object id.
    request: String,
    /// The ticket of this repository, by key or object id.
    ticket: String,
}

/// The arguments of `nxs request unlink`.
#[derive(Debug, Args)]
pub struct UnlinkArgs {
    /// The ticket of this repository, by key or object id.
    ticket: String,
}

pub fn link(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: LinkArgs,
) -> Result<Done, CliError> {
    let (engine, repository) = open(dir, options)?;
    let ticket = block_on(engine.request_link(&repository, &args.request, &args.ticket))?;
    Ok(Done {
        verb: Verb::LinkedRequest,
        record: ticket.into(),
    })
}

pub fn unlink(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: UnlinkArgs,
) -> Result<Done, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let ticket = block_on(engine.request_unlink(&args.ticket))?;
    Ok(Done {
        verb: Verb::UnlinkedRequest,
        record: ticket.into(),
    })
}
