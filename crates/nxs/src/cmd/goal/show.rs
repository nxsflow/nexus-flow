//! `nxs goal show <goal>` (RFC 0005, "Public surfaces this RFC brings"), through the seam's
//! `Engine::goal`: the goal, by key or object id, with this repository's tickets that serve it.
//! The goal is looked for in the repository space, then the coordination space;
//! `--coordination` looks in the coordination space only.

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{DataDirError, GoalScope, Options};

use super::record::Record;
use crate::block_on::block_on;
use crate::error::CliError;

/// The arguments of `nxs goal show`.
#[derive(Debug, Args)]
pub struct ShowArgs {
    /// The goal, by key or object id.
    #[arg(value_name = "goal")]
    goal: String,
    /// The goal of the coordination space, when the repository space holds the key too.
    #[arg(long)]
    coordination: bool,
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ShowArgs,
) -> Result<Record, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let scope = if args.coordination {
        GoalScope::Coordination
    } else {
        GoalScope::Any
    };
    Ok(block_on(engine.goal_in(&args.goal, scope))?.into())
}
