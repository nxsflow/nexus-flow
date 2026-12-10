//! `nxs ticket claim <key> [--assignee <identity>]`, `nxs ticket close <key> --reason <text | ->
//! [--as done|canceled|replaced] [--replaced-by <key>]` and `nxs ticket reopen <key> --reason
//! <text>` (RFC 0002, "Statuses, closing and reopening", "Who holds a ticket"), through
//! `Engine::ticket_claim`, `Engine::ticket_close` and `Engine::ticket_reopen`; each prints the
//! ticket as `nxs ticket show` prints it, and
//! in a terminal one line ([`Done`]). `--reason -` reads a close's reason from stdin. The
//! checks are the store's.

use std::io::Read;
use std::path::Path;

use clap::Args;
use nexus_flow_facade::{DataDirError, Options, TicketClose};

use super::read_stdin;
use super::record::{Done, Verb};
use crate::block_on::block_on;
use crate::error::CliError;

/// The arguments of `nxs ticket claim`.
#[derive(Debug, Args)]
pub struct ClaimArgs {
    /// The ticket's key, such as ka.42, or its object id.
    key: String,
    /// Who takes it, member:<member id> or account:<account fingerprint>; the member nxs runs as
    /// when left out.
    #[arg(long, value_name = "identity")]
    assignee: Option<String>,
}

/// The arguments of `nxs ticket close`.
#[derive(Debug, Args)]
pub struct CloseArgs {
    /// The ticket's key, such as ka.42, or its object id.
    key: String,
    /// Why it is closed, kept as its closing comment; `-` reads it from stdin.
    #[arg(long, value_name = "text | -")]
    reason: String,
    /// The resolution: done (the default, which needs a work link), canceled or replaced.
    #[arg(long = "as", value_name = "resolution")]
    resolution: Option<String>,
    /// For --as replaced: the ticket that carries the work on.
    #[arg(long, value_name = "key")]
    replaced_by: Option<String>,
}

/// The arguments of `nxs ticket reopen`.
#[derive(Debug, Args)]
pub struct ReopenArgs {
    /// The ticket's key, such as ka.42, or its object id.
    key: String,
    /// Why it is opened again, added as a note.
    #[arg(long, value_name = "text")]
    reason: String,
}

pub fn claim(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ClaimArgs,
) -> Result<Done, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let ticket = block_on(engine.ticket_claim(&args.key, args.assignee.as_deref()))?;
    Ok(Done {
        verb: Verb::Claimed,
        record: ticket.into(),
    })
}

pub fn close(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: CloseArgs,
    stdin: &mut dyn Read,
) -> Result<Done, CliError> {
    let reason = if args.reason == "-" {
        read_stdin(stdin)?
    } else {
        args.reason
    };
    let close = TicketClose {
        reason,
        resolution: args.resolution,
        replaced_by: args.replaced_by,
    };
    let engine = crate::run_as::engine(dir, options)?;
    let ticket = block_on(engine.ticket_close(&args.key, close))?;
    Ok(Done {
        verb: Verb::Closed,
        record: ticket.into(),
    })
}

pub fn reopen(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ReopenArgs,
) -> Result<Done, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let ticket = block_on(engine.ticket_reopen(&args.key, &args.reason))?;
    Ok(Done {
        verb: Verb::Reopened,
        record: ticket.into(),
    })
}
