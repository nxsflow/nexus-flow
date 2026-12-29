//! `nxs needs-owner` (RFC 0014, "Commands"): the owner's board, each verb through its `Engine`
//! counterpart, acting for the repository `nexus-flow.toml` names. `post` writes an entry, `list`
//! and `show` read the board, `reply` adds to an entry's thread, `done`, `reopen`, `close` and
//! `priority` change it by `nxs`'s rule, and `watch` prints the board's changes as they come.
//! Every verb but `list` and `watch` prints the entry as `show` does ([`record`]).
//!
//! The commands run as the member a command runs as: the session `NXS_SESSION` names when it is
//! set, otherwise the device. A person's device may do everything; pm posts and replies, and marks
//! its own `pr` and `ticket` entries done or closes its entries; a role session reads only.

use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use clap::{Args, Subcommand};
use nexus_flow_facade::{
    BoardFilter, BoardPost, DataDirError, Engine, GoalChoice, Options, Repository,
};

use crate::block_on::block_on;
use crate::error::CliError;
use crate::manufaktio::Host;
use crate::output::Format;
use crate::Outcome;

pub(crate) mod record;
mod watch;

use record::{Listed, Shown};

/// The verbs of `nxs needs-owner`.
#[derive(Debug, Subcommand)]
pub enum NeedsOwnerCommand {
    /// Post an entry that needs the owner: a PR, a ticket, or anything else by its URL.
    Post(PostArgs),
    /// The board: the open entries with the owner's turn, in the board's order.
    List(ListArgs),
    /// Show an entry, by key or object id, with its thread.
    Show(EntryArgs),
    /// Reply to an entry, which gives the turn to the other side.
    Reply(ReplyArgs),
    /// Mark an open entry done.
    Done(DoneArgs),
    /// Open a done entry again, with a reason.
    Reopen(ReasonArgs),
    /// Close an open entry, with a reason.
    Close(ReasonArgs),
    /// Give an entry another priority, P0 to P4.
    Priority(PriorityArgs),
    /// Print the open entries, then one JSON line per post, reply and change, as it arrives.
    ///
    /// The watch syncs while it runs, through the relay `nxs sync` uses: run no `nxs sync --watch`
    /// beside it, since a change another process syncs into the database first does not reach
    /// the watch.
    Watch(watch::WatchArgs),
}

/// The arguments of `nxs needs-owner post`. The kind follows from `--pr`, `--ticket` alone, or
/// `--url`.
#[derive(Debug, Args)]
pub struct PostArgs {
    /// The pull request's number in this repository.
    #[arg(long, value_name = "n", allow_negative_numbers = true)]
    pr: Option<i64>,
    /// The ticket, by key.
    #[arg(long, value_name = "key")]
    ticket: Option<String>,
    /// Anything else, by its URL.
    #[arg(long, value_name = "url")]
    url: Option<String>,
    /// What the owner is asked, in one line.
    #[arg(long, value_name = "text")]
    summary: Option<String>,
    /// The entry's priority.
    #[arg(long, value_name = "P0..P4", value_parser = priority)]
    priority: i64,
    /// The goal the entry serves, by key or object id.
    #[arg(long, value_name = "goal", conflicts_with = "no_goal")]
    goal: Option<String>,
    /// The entry serves no goal.
    #[arg(long)]
    no_goal: bool,
    /// The chat the entry belongs to, by its URL.
    #[arg(long, value_name = "url")]
    chat: Option<String>,
    /// The ticket's priority, for a ticket outside nexus-flow.
    #[arg(long, value_name = "P0..P4", value_parser = priority)]
    ticket_priority: Option<i64>,
}

/// The arguments of `nxs needs-owner list`.
#[derive(Debug, Args)]
pub struct ListArgs {
    /// This repository's open entries, whoever's turn it is.
    #[arg(long)]
    mine: bool,
    /// Add the held entries, with their reasons.
    #[arg(long)]
    held: bool,
    /// Every entry of every state.
    #[arg(long)]
    all: bool,
}

/// An entry, by key or object id.
#[derive(Debug, Args)]
pub struct EntryArgs {
    /// The entry, by key or object id.
    entry: String,
}

/// The arguments of `nxs needs-owner reply`.
#[derive(Debug, Args)]
pub struct ReplyArgs {
    /// The entry, by key or object id.
    entry: String,
    /// The reply, Markdown.
    #[arg(long, value_name = "text")]
    body: String,
}

/// The arguments of `nxs needs-owner done`.
#[derive(Debug, Args)]
pub struct DoneArgs {
    /// The entry, by key or object id.
    entry: String,
    /// What was done.
    #[arg(long, value_name = "text")]
    comment: Option<String>,
}

/// The arguments of `nxs needs-owner reopen` and `close`.
#[derive(Debug, Args)]
pub struct ReasonArgs {
    /// The entry, by key or object id.
    entry: String,
    /// Why.
    #[arg(long, value_name = "text")]
    reason: String,
}

/// The arguments of `nxs needs-owner priority`.
#[derive(Debug, Args)]
pub struct PriorityArgs {
    /// The entry, by key or object id.
    entry: String,
    /// The new priority.
    #[arg(value_name = "P0..P4", value_parser = priority)]
    priority: i64,
    /// Why.
    #[arg(long, value_name = "text")]
    reason: Option<String>,
}

/// A priority as RFC 0014 writes it, `P0` to `P4`.
fn priority(text: &str) -> Result<i64, String> {
    let digits = text
        .strip_prefix('P')
        .or_else(|| text.strip_prefix('p'))
        .unwrap_or(text);
    match digits.parse::<i64>() {
        Ok(n) if (0..=4).contains(&n) && digits.len() == 1 => Ok(n),
        _ => Err(format!("{text} is not a priority: give P0 to P4")),
    }
}

/// Runs `nxs needs-owner <verb>` in `dir`, with `out` for the lines `watch` writes as they come.
pub fn run(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: NeedsOwnerCommand,
    format: Format,
    out: &mut dyn Write,
) -> Outcome {
    let printed = match command {
        NeedsOwnerCommand::Watch(args) => {
            watch::watch(dir, host, options, args, out).map(|()| String::new())
        }
        NeedsOwnerCommand::List(args) => list(dir, options, args).map(|r| format.render(&r)),
        command => entry(dir, options, command).map(|r| format.render(&r)),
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

/// The engine of the member the command runs as, and the repository it acts for, when the
/// coordination space holds the checkout's.
fn open(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Result<(Engine, Option<Repository>), CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let repository = block_on(engine.repository()).ok();
    Ok((engine, repository))
}

/// [`open`], syncing through the stage's relay with a relay token when the member signed in to
/// manufakt.io, as `nxs needs-owner watch` keeps it open ([`crate::run_as::relayed_engine`]).
fn open_relayed(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Result<(Engine, Option<Repository>), CliError> {
    let engine = crate::run_as::relayed_engine(dir, host, options)?;
    let repository = block_on(engine.repository()).ok();
    Ok((engine, repository))
}

fn list(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ListArgs,
) -> Result<Listed, CliError> {
    let filter = BoardFilter {
        held: args.held,
        mine: args.mine,
        all: args.all,
        repository: None,
    };
    let (engine, repository) = open(dir, options)?;
    Ok(block_on(engine.board(repository.as_ref(), &filter))?.into())
}

/// Runs a verb that prints one entry as `show` does.
fn entry(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: NeedsOwnerCommand,
) -> Result<Shown, CliError> {
    let (engine, repository) = open(dir, options)?;
    let own = repository.as_ref();
    let detail = match command {
        NeedsOwnerCommand::Post(args) => {
            let goal = match (args.goal, args.no_goal) {
                (Some(goal), _) => GoalChoice::Goal(goal),
                (None, true) => GoalChoice::NoGoal,
                (None, false) => GoalChoice::Unset,
            };
            let post = BoardPost {
                pr: args.pr,
                ticket: args.ticket,
                url: args.url,
                summary: args.summary.unwrap_or_default(),
                priority: args.priority,
                goal,
                chat: args.chat,
                ticket_priority: args.ticket_priority,
            };
            let repository = match repository {
                Some(repository) => repository,
                None => block_on(engine.repository())?,
            };
            block_on(engine.board_post(&repository, post))?
        }
        NeedsOwnerCommand::Show(args) => block_on(engine.board_entry(&args.entry))?,
        NeedsOwnerCommand::Reply(args) => {
            block_on(engine.board_reply(own, &args.entry, &args.body))?
        }
        NeedsOwnerCommand::Done(args) => {
            block_on(engine.board_done(own, &args.entry, args.comment.as_deref()))?
        }
        NeedsOwnerCommand::Reopen(args) => {
            block_on(engine.board_reopen(own, &args.entry, &args.reason))?
        }
        NeedsOwnerCommand::Close(args) => {
            block_on(engine.board_close(own, &args.entry, &args.reason))?
        }
        NeedsOwnerCommand::Priority(args) => block_on(engine.board_priority(
            own,
            &args.entry,
            args.priority,
            args.reason.as_deref(),
        ))?,
        NeedsOwnerCommand::List(_) | NeedsOwnerCommand::Watch(_) => {
            unreachable!("list and watch print no single entry")
        }
    };
    Ok(detail.into())
}
