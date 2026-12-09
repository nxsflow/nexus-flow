//! `nxs request accept`, `decline`, `done` and `reopen` (RFC 0009, "Status"), each through
//! `Engine::request_transition` for the repository `nexus-flow.toml` names. `accept` and `done`
//! take an optional `--comment`, `decline` and `reopen` a `--reason` the store requires not blank;
//! each becomes the body of the thread entry of kind `status` the move writes. Each prints the
//! request as `nxs request show` does.

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{DataDirError, Options, RequestTransition};

use super::open;
use super::record::Shown;
use crate::block_on::block_on;
use crate::error::CliError;

/// The arguments of `nxs request accept` and `nxs request done`.
#[derive(Debug, Args)]
pub struct CommentedArgs {
    /// The request, by key or object id.
    request: String,
    /// A comment for the request's thread, Markdown.
    #[arg(long, value_name = "text")]
    comment: Option<String>,
}

/// The arguments of `nxs request decline` and `nxs request reopen`.
#[derive(Debug, Args)]
pub struct ReasonedArgs {
    /// The request, by key or object id.
    request: String,
    /// Why, for the request's thread, Markdown; required.
    #[arg(long, value_name = "text")]
    reason: Option<String>,
}

/// Takes `transition` on the request `request`, with `text` as its comment or reason.
pub fn transition(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    request: &str,
    transition: RequestTransition,
    text: Option<&str>,
) -> Result<Shown, CliError> {
    let (engine, repository) = open(dir, options)?;
    Ok(block_on(engine.request_transition(&repository, request, transition, text))?.into())
}

impl CommentedArgs {
    pub fn run(
        self,
        dir: &Path,
        options: impl FnOnce() -> Result<Options, DataDirError>,
        verb: RequestTransition,
    ) -> Result<Shown, CliError> {
        transition(dir, options, &self.request, verb, self.comment.as_deref())
    }
}

impl ReasonedArgs {
    pub fn run(
        self,
        dir: &Path,
        options: impl FnOnce() -> Result<Options, DataDirError>,
        verb: RequestTransition,
    ) -> Result<Shown, CliError> {
        transition(dir, options, &self.request, verb, self.reason.as_deref())
    }
}
