//! `nxs ticket work <key> (--pr <url> [--branch <name>] | --branch <name> | --artifact <url>)
//! [--state open|merged|closed] [--commit <sha>]` (RFC 0002, "Work links"): adds a work link to
//! the ticket, or updates its link with the same URL or branch, through `Engine::ticket_work`,
//! and prints the ticket as `nxs ticket show` prints it, in a terminal one line
//! ([`Done`]). The checks are the store's.

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{DataDirError, NewWork, Options};

use super::record::{Done, Verb};
use crate::block_on::block_on;
use crate::error::CliError;

/// The arguments of `nxs ticket work`.
#[derive(Debug, Args)]
pub struct WorkArgs {
    /// The ticket's key, such as ka.42, or its object id.
    key: String,
    /// The PR's URL.
    #[arg(long, value_name = "url")]
    pr: Option<String>,
    /// The branch name: the PR's, or a branch linked alone.
    #[arg(long, value_name = "name")]
    branch: Option<String>,
    /// The URL of what a role outside the repository produced.
    #[arg(long, value_name = "url")]
    artifact: Option<String>,
    /// For a PR: open, merged or closed; a new PR is open.
    #[arg(long, value_name = "state")]
    state: Option<String>,
    /// For a merged PR: the commit on the base branch.
    #[arg(long, value_name = "sha")]
    commit: Option<String>,
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: WorkArgs,
) -> Result<Done, CliError> {
    let link = args
        .pr
        .clone()
        .or_else(|| args.artifact.clone())
        .or_else(|| args.branch.clone())
        .unwrap_or_default();
    let work = NewWork {
        pr: args.pr,
        branch: args.branch,
        artifact: args.artifact,
        state: args.state,
        commit: args.commit,
    };
    let engine = crate::run_as::engine(dir, options)?;
    let ticket = block_on(engine.ticket_work(&args.key, work))?;
    Ok(Done {
        verb: Verb::Linked { link },
        record: ticket.into(),
    })
}
