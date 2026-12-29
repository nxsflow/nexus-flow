//! `nxs request` (RFC 0009, "Public surfaces this RFC brings"): one noun and a verb, each acting
//! for the repository `nexus-flow.toml` names, which `Engine::repository` gives. `create` writes a
//! request through `Engine::request_create`, `list` reads them through `Engine::requests`, `show`
//! reads one through `Engine::request`, `comment` adds a thread entry through
//! `Engine::request_comment`, and `accept`, `decline`, `done` and `reopen` move the request by
//! `nxs`'s rule through `Engine::request_transition` ([`status`]). Every verb but `list`, `link` and
//! `unlink` prints the request as `show` does, and `list` the requests as rows ([`record`]). No verb
//! edits or deletes a thread entry. `link` and `unlink` set and clear a ticket's request through
//! `Engine::request_link` and `Engine::request_unlink`, and print the ticket as `nxs ticket show`
//! does ([`link`]). `watch` writes the repository's open and accepted requests, then one line
//! per change as it comes, through `Engine::request_watch` ([`watch`]).
//!
//! The request commands run as the member a command runs as (RFC 0001, "Reading and writing"):
//! the session `NXS_SESSION` names when it is set, otherwise the device. A role session is
//! refused every one of them with `forbidden` (RFC 0009, "Members and roles").

use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;

use clap::Subcommand;
use nexus_flow_facade::{DataDirError, Engine, Options, Repository, RequestTransition};

use crate::block_on::block_on;
use crate::error::CliError;
use crate::manufaktio::Host;
use crate::output::Format;
use crate::Outcome;

mod basic;
mod link;
pub(crate) mod record;
mod status;
mod watch;

/// The verbs of `nxs request`.
#[derive(Debug, Subcommand)]
pub enum RequestCommand {
    /// Ask another repository of the group for work, by its name.
    Create(basic::CreateArgs),
    /// List the repository's requests, incoming and outgoing, open or accepted by default: those
    /// that serve a goal in focus first, then oldest first.
    List(basic::ListArgs),
    /// Show a request, by key or object id, with its thread and this repository's tickets for it.
    Show(basic::ShowArgs),
    /// Add a comment to a request's thread.
    Comment(basic::CommentArgs),
    /// Accept an open request addressed to this repository.
    Accept(status::CommentedArgs),
    /// Decline an open or accepted request addressed to this repository, with a reason.
    Decline(status::ReasonedArgs),
    /// Mark an accepted request addressed to this repository done.
    Done(status::CommentedArgs),
    /// Reopen a declined or done request this repository asked, with a reason.
    Reopen(status::ReasonedArgs),
    /// Link a ticket of this repository to a request: it serves a request addressed to this
    /// repository, and waits for one this repository asked.
    Link(link::LinkArgs),
    /// Clear the request a ticket of this repository is linked to.
    Unlink(link::UnlinkArgs),
    /// Print the repository's open and accepted requests, then one JSON line per change to its
    /// requests, their threads and the requests its tickets link, as the change arrives.
    Watch(watch::WatchArgs),
}

/// Runs `nxs request <verb>` in `dir`, with `stdin` for a body read from it, and `out` for the
/// lines `watch` writes as they come.
pub fn run(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: RequestCommand,
    format: Format,
    stdin: &mut dyn Read,
    out: &mut dyn Write,
) -> Outcome {
    let printed = match command {
        RequestCommand::Create(args) => {
            basic::create(dir, options, args, stdin).map(|r| format.render(&r))
        }
        RequestCommand::List(args) => basic::list(dir, options, args).map(|r| format.render(&r)),
        RequestCommand::Show(args) => basic::show(dir, options, args).map(|r| format.render(&r)),
        RequestCommand::Comment(args) => {
            basic::comment(dir, options, args, stdin).map(|r| format.render(&r))
        }
        RequestCommand::Accept(args) => args
            .run(dir, options, RequestTransition::Accept)
            .map(|r| format.render(&r)),
        RequestCommand::Decline(args) => args
            .run(dir, options, RequestTransition::Decline)
            .map(|r| format.render(&r)),
        RequestCommand::Done(args) => args
            .run(dir, options, RequestTransition::Done)
            .map(|r| format.render(&r)),
        RequestCommand::Reopen(args) => args
            .run(dir, options, RequestTransition::Reopen)
            .map(|r| format.render(&r)),
        RequestCommand::Link(args) => link::link(dir, options, args).map(|r| format.render(&r)),
        RequestCommand::Unlink(args) => link::unlink(dir, options, args).map(|r| format.render(&r)),
        RequestCommand::Watch(args) => {
            watch::watch(dir, host, options, args, out).map(|()| String::new())
        }
    };
    match printed {
        Ok(stdout) => Outcome {
            stdout: stdout.into_bytes(),
            stderr: Vec::new(),
            code: 0,
        },
        Err(e) => e.outcome(format),
    }
}

/// The engine of the member the command runs as, and the repository it acts for.
fn open(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Result<(Engine, Repository), CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let repository = block_on(engine.repository())?;
    Ok((engine, repository))
}

/// [`open`], syncing through the stage's relay with a relay token when the member signed in to
/// manufakt.io, as `nxs request watch` keeps it open ([`crate::run_as::relayed_engine`]).
fn open_relayed(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Result<(Engine, Repository), CliError> {
    let engine = crate::run_as::relayed_engine(dir, host, options)?;
    let repository = block_on(engine.repository())?;
    Ok((engine, repository))
}
