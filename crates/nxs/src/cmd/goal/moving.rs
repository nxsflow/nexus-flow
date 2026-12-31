//! `nxs goal move <goal> --consumer <repository> [--contributor <repository>]...` (RFC 0013,
//! "Moving a goal to the coordination"), through the seam's `Engine::goal_move`: the repository
//! goal moves to the coordination space, serving the consumer, and is set `moved`; the tickets
//! that served it serve the coordination goal, which it prints as `nxs goal show` prints one.
//! There is no move back: `goal_move_is_one_way`.
//!
//! `nxs goal contributor add <goal> <repository>`, through `Engine::goal_contributor_add`, adds a
//! contributor to a coordination goal; none is removed.

use std::path::Path;

use clap::{Args, Subcommand};
use nexus_flow_facade::{DataDirError, Options};

use super::record::{Record, Verb};
use crate::block_on::block_on;
use crate::error::CliError;

/// The arguments of `nxs goal move`.
#[derive(Debug, Args)]
pub struct MoveArgs {
    /// The repository goal, by key or object id.
    #[arg(value_name = "goal")]
    goal: String,
    /// The repository the coordination goal serves, by its name in the coordination space.
    #[arg(long, value_name = "repository")]
    consumer: Option<String>,
    /// A repository that likely contributes to it, by its name in the coordination space; repeat
    /// it for several.
    #[arg(long, value_name = "repository")]
    contributor: Vec<String>,
}

pub fn run_move(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: MoveArgs,
) -> Result<Record, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let moved =
        block_on(engine.goal_move(&args.goal, args.consumer.as_deref(), &args.contributor))?;
    Ok(Record::from(moved).by(Verb::Move))
}

/// The verbs of `nxs goal contributor`.
#[derive(Debug, Subcommand)]
pub enum ContributorCommand {
    /// Add a repository to the contributors of a coordination goal; none is removed.
    Add(ContributorArgs),
}

/// The arguments of `nxs goal contributor add`.
#[derive(Debug, Args)]
pub struct ContributorArgs {
    /// The coordination goal, by key or object id.
    #[arg(value_name = "goal")]
    goal: String,
    /// The repository, by its name in the coordination space.
    #[arg(value_name = "repository")]
    repository: String,
}

pub fn run_contributor(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: ContributorCommand,
) -> Result<Record, CliError> {
    let ContributorCommand::Add(args) = command;
    let engine = crate::run_as::engine(dir, options)?;
    let goal = block_on(engine.goal_contributor_add(&args.goal, &args.repository))?;
    Ok(Record::from(goal).by(Verb::Contributor))
}
