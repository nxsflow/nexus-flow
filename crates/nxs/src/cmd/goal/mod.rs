//! `nxs goal` (RFC 0005, "Public surfaces this RFC brings"; RFC 0013, "Goals"): one noun and a
//! verb. `add` writes a goal into the repository space, or with `--coordination` into the
//! coordination space, through `Engine::goal_add`, `status` changes its status
//! through `Engine::goal_status` and `edit` its text or its place through `Engine::goal_edit`;
//! each prints the goal as `show` does, through `Engine::goal`, as one record ([`record`]).
//! `list` prints the goals through `Engine::goals`. `move` moves a repository goal to the
//! coordination through `Engine::goal_move`, and `contributor add` adds a coordination goal's
//! contributor through `Engine::goal_contributor_add` ([`moving`]). No verb deletes a goal: one
//! that no longer matters is `dropped`.
//!
//! A goal is named by key or object id, looked for in the repository space first, then the
//! coordination space; a key both hold is `ambiguous_key`, and `--coordination` names the
//! coordination's ([`named`]).

use std::io::Read;
use std::path::Path;

use clap::Subcommand;
use nexus_flow_facade::{DataDirError, Engine, GoalScope, Options};

use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::Format;
use crate::Outcome;

mod add;
mod edit;
mod list;
mod moving;
mod record;
mod show;
mod status;

/// The verbs of `nxs goal`.
#[derive(Debug, Subcommand)]
pub enum GoalCommand {
    /// Add a goal to the repository space, or with --coordination --consumer <repository> to the
    /// coordination space: later, or in focus with --focus; a goal an agent adds is proposed.
    Add(add::AddArgs),
    /// List the goals, the repository's, then the coordination's: in focus in their order, then
    /// proposed and later; --all adds reached and dropped.
    List(list::ListArgs),
    /// Show a goal with this repository's tickets that serve it.
    Show(show::ShowArgs),
    /// Set a goal's status: proposed, focus, later, reached or dropped; only a person sets one
    /// other than proposed, and only nxs goal move sets moved.
    Status(status::StatusArgs),
    /// Change a goal's text, or move a goal in focus with --first, --last, --before or --after;
    /// only a person moves one.
    Edit(edit::EditArgs),
    /// Move a repository goal to the coordination space, serving --consumer <repository>; the
    /// tickets that serve it follow. There is no move back.
    Move(moving::MoveArgs),
    /// Add a repository to the contributors of a coordination goal.
    #[command(subcommand)]
    Contributor(moving::ContributorCommand),
}

/// What names the goal `goal` for a verb: the text itself, or with `coordination` the object id
/// of the coordination space's goal it names, so that a key the repository space holds too
/// names the coordination's.
pub(super) fn named(engine: &Engine, goal: &str, coordination: bool) -> Result<String, CliError> {
    if !coordination {
        return Ok(goal.to_owned());
    }
    Ok(block_on(engine.goal_in(goal, GoalScope::Coordination))?
        .goal
        .id)
}

/// Runs `nxs goal <verb>` in `dir`, with `stdin` for a description read from it.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: GoalCommand,
    format: Format,
    stdin: &mut dyn Read,
) -> Outcome {
    let printed = match command {
        GoalCommand::Add(args) => add::run(dir, options, args, stdin).map(|r| format.render(&r)),
        GoalCommand::List(args) => list::run(dir, options, args).map(|r| format.render(&r)),
        GoalCommand::Show(args) => show::run(dir, options, args).map(|r| format.render(&r)),
        GoalCommand::Status(args) => status::run(dir, options, args).map(|r| format.render(&r)),
        GoalCommand::Edit(args) => edit::run(dir, options, args, stdin).map(|r| format.render(&r)),
        GoalCommand::Move(args) => moving::run_move(dir, options, args).map(|r| format.render(&r)),
        GoalCommand::Contributor(command) => {
            moving::run_contributor(dir, options, command).map(|r| format.render(&r))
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
