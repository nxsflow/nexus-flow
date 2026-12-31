//! `nxs goal status <goal> <status>` (RFC 0005, "Status", "Public surfaces this RFC brings"),
//! through the seam's `Engine::goal_status`: it sets the goal's status, with `--comment` for the
//! reason, and prints the goal as `nxs goal show` prints one. A goal that goes into focus goes
//! last, or next to a goal in focus with `--before` or `--after`. Only a person's device sets a
//! status other than `proposed`.

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{DataDirError, GoalPlace, GoalStatus, Options, StatusChange};

use super::record::{Record, Verb};
use crate::block_on::block_on;
use crate::error::{CliError, Kind};

/// The arguments of `nxs goal status`.
#[derive(Debug, Args)]
pub struct StatusArgs {
    /// The goal, by key or object id.
    #[arg(value_name = "goal")]
    goal: String,
    /// The new status: proposed, focus, later, reached or dropped.
    #[arg(value_name = "status")]
    status: String,
    /// For focus: place it right before this goal in focus, by key or object id.
    #[arg(long, value_name = "goal", conflicts_with = "after")]
    before: Option<String>,
    /// For focus: place it right after this goal in focus, by key or object id.
    #[arg(long, value_name = "goal")]
    after: Option<String>,
    /// Why the status changes.
    #[arg(long, value_name = "text")]
    comment: Option<String>,
    /// The goal of the coordination space, when the repository space holds the key too.
    #[arg(long)]
    coordination: bool,
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: StatusArgs,
) -> Result<Record, CliError> {
    let status: GoalStatus = args.status.parse().map_err(|e| CliError {
        kind: Kind::Validation,
        msg: format!("{e}"),
    })?;
    let place = match (args.before, args.after) {
        (Some(goal), _) => Some(GoalPlace::Before(goal)),
        (None, Some(goal)) => Some(GoalPlace::After(goal)),
        (None, None) => None,
    };
    let change = StatusChange {
        status,
        place,
        comment: args.comment,
    };
    let engine = crate::run_as::engine(dir, options)?;
    let goal = super::named(&engine, &args.goal, args.coordination)?;
    let goal = block_on(engine.goal_status(&goal, change))?;
    // Printed as `nxs goal show` prints it, with the tickets that serve the goal.
    let shown = block_on(engine.goal(&goal.id))?;
    Ok(Record::from(shown).by(Verb::Status))
}
