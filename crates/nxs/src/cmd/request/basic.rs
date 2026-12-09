//! `nxs request create`, `list`, `show` and `comment` (RFC 0009, "Public surfaces this RFC
//! brings"), each through its `Engine` counterpart for the repository `nexus-flow.toml` names.
//!
//! The body of `create` comes from `--body` or `--body-file`, and that of `comment` from
//! `--body`; `-` reads it from stdin.

use std::io::Read;
use std::path::{Path, PathBuf};

use clap::Args;
use nexus_flow_facade::{
    DataDirError, Direction, NewRequest, Options, RequestFilter, RequestStatus,
};

use super::open;
use super::record::{Listed, Shown};
use crate::block_on::block_on;
use crate::error::{CliError, Kind};

/// The arguments of `nxs request create`. The title is checked by the store.
#[derive(Debug, Args)]
pub struct CreateArgs {
    /// The name of the repository asked, as nxs repository list shows it.
    #[arg(long, value_name = "repository name")]
    to: String,
    /// What is asked, in one line.
    #[arg(long, value_name = "text")]
    title: Option<String>,
    /// The request in full, Markdown; `-` reads it from stdin.
    #[arg(long, value_name = "text | -", conflicts_with = "body_file")]
    body: Option<String>,
    /// A file that holds the body; `-` reads stdin.
    #[arg(long, value_name = "path")]
    body_file: Option<PathBuf>,
    /// The goal the request serves, by key or object id.
    #[arg(long, value_name = "goal")]
    goal: Option<String>,
}

/// The arguments of `nxs request list`.
#[derive(Debug, Args)]
pub struct ListArgs {
    /// Only the requests addressed to this repository.
    #[arg(long, conflicts_with = "outgoing")]
    incoming: bool,
    /// Only the requests this repository asked.
    #[arg(long)]
    outgoing: bool,
    /// Only the requests of this status; repeat it for several. Open and accepted by default.
    #[arg(long, value_name = "status", value_parser = status)]
    status: Vec<RequestStatus>,
    /// Every request of the coordination space, not only this repository's.
    #[arg(long)]
    all: bool,
}

/// The arguments of `nxs request show`.
#[derive(Debug, Args)]
pub struct ShowArgs {
    /// The request, by key or object id.
    request: String,
}

/// The arguments of `nxs request comment`.
#[derive(Debug, Args)]
pub struct CommentArgs {
    /// The request, by key or object id.
    request: String,
    /// The comment, Markdown; `-` reads it from stdin.
    #[arg(long, value_name = "text | -")]
    body: String,
}

fn status(text: &str) -> Result<RequestStatus, String> {
    text.parse()
        .map_err(|e: nexus_flow_facade::NotARequestStatus| e.to_string())
}

pub fn create(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: CreateArgs,
    stdin: &mut dyn Read,
) -> Result<Shown, CliError> {
    let body = match (args.body, args.body_file) {
        (Some(text), _) if text == "-" => Some(read_stdin(stdin)?),
        (Some(text), _) => Some(text),
        (None, Some(path)) if path.as_os_str() == "-" => Some(read_stdin(stdin)?),
        (None, Some(path)) => Some(read_file(&dir.join(path))?),
        (None, None) => None,
    };
    let request = NewRequest {
        to: args.to,
        title: args.title.unwrap_or_default(),
        body,
        goal: args.goal,
    };
    let (engine, repository) = open(dir, options)?;
    Ok(block_on(engine.request_create(&repository, request))?.into())
}

pub fn list(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ListArgs,
) -> Result<Listed, CliError> {
    let direction = match (args.incoming, args.outgoing) {
        (true, _) => Some(Direction::Incoming),
        (false, true) => Some(Direction::Outgoing),
        (false, false) => None,
    };
    let filter = RequestFilter {
        direction,
        statuses: args.status,
        all: args.all,
    };
    let (engine, repository) = open(dir, options)?;
    Ok(block_on(engine.requests(&repository, &filter))?.into())
}

pub fn show(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ShowArgs,
) -> Result<Shown, CliError> {
    let (engine, repository) = open(dir, options)?;
    Ok(block_on(engine.request(&repository, &args.request))?.into())
}

pub fn comment(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: CommentArgs,
    stdin: &mut dyn Read,
) -> Result<Shown, CliError> {
    let body = if args.body == "-" {
        read_stdin(stdin)?
    } else {
        args.body
    };
    let (engine, repository) = open(dir, options)?;
    Ok(block_on(engine.request_comment(&repository, &args.request, &body))?.into())
}

fn read_stdin(stdin: &mut dyn Read) -> Result<String, CliError> {
    let mut text = String::new();
    stdin.read_to_string(&mut text).map_err(|e| CliError {
        kind: Kind::Io,
        msg: format!("stdin cannot be read as UTF-8 text: {e}"),
    })?;
    Ok(text)
}

fn read_file(path: &Path) -> Result<String, CliError> {
    std::fs::read_to_string(path).map_err(|e| CliError {
        kind: Kind::Io,
        msg: format!("the body file {} cannot be read: {e}", path.display()),
    })
}
