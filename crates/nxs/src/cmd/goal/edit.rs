//! `nxs goal edit <goal>` (RFC 0005, "The order of the goals in focus", "Public surfaces this RFC
//! brings"), through the seam's `Engine::goal_edit`: it changes the goal's text fields and moves
//! a goal in focus with `--first`, `--last`, `--before` or `--after`, writing that goal alone, and
//! prints the goal as `nxs goal show` prints one. Only a person's device moves a goal. A blank
//! description, `--reached-when` or `--owner` unsets it; the description comes from stdin when
//! `--description` or `--description-file` is `-`.

use std::io::Read;
use std::path::{Path, PathBuf};

use clap::Args;
use nexus_flow_facade::{DataDirError, GoalEdit, GoalPlace, Options};

use super::add::{read_file, read_stdin};
use super::record::{Record, Verb};
use crate::block_on::block_on;
use crate::error::CliError;

/// The arguments of `nxs goal edit`; at most one place.
#[derive(Debug, Args)]
pub struct EditArgs {
    /// The goal, by key or object id.
    #[arg(value_name = "goal")]
    goal: String,
    /// The goal in one line.
    #[arg(long, value_name = "text")]
    title: Option<String>,
    /// Why it matters, Markdown; `-` reads it from stdin.
    #[arg(long, value_name = "text | -", conflicts_with = "description_file")]
    description: Option<String>,
    /// A file that holds the description; `-` reads stdin.
    #[arg(long, value_name = "path")]
    description_file: Option<PathBuf>,
    /// What "reached" means, as a check a person can make.
    #[arg(long, value_name = "text")]
    reached_when: Option<String>,
    /// The day it is due, YYYY-MM-DD; an empty one clears it.
    #[arg(long, value_name = "YYYY-MM-DD")]
    target_date: Option<String>,
    /// Who answers for it: member:<member id> or account:<account fingerprint>.
    #[arg(long, value_name = "identity")]
    owner: Option<String>,
    /// Move it first among the goals in focus.
    #[arg(long, conflicts_with_all = ["last", "before", "after"])]
    first: bool,
    /// Move it last among the goals in focus.
    #[arg(long, conflicts_with_all = ["before", "after"])]
    last: bool,
    /// Move it right before this goal in focus, by key or object id.
    #[arg(long, value_name = "goal", conflicts_with = "after")]
    before: Option<String>,
    /// Move it right after this goal in focus, by key or object id.
    #[arg(long, value_name = "goal")]
    after: Option<String>,
    /// The repository a coordination goal serves, by its name in the coordination space.
    #[arg(long, value_name = "repository")]
    consumer: Option<String>,
    /// The goal of the coordination space, when the repository space holds the key too.
    #[arg(long)]
    coordination: bool,
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: EditArgs,
    stdin: &mut dyn Read,
) -> Result<Record, CliError> {
    let description = match (args.description, args.description_file) {
        (Some(text), _) if text == "-" => Some(read_stdin(stdin)?),
        (Some(text), _) => Some(text),
        (None, Some(path)) if path.as_os_str() == "-" => Some(read_stdin(stdin)?),
        (None, Some(path)) => Some(read_file(&dir.join(path))?),
        (None, None) => None,
    };
    let place = match (args.first, args.last, args.before, args.after) {
        (true, ..) => Some(GoalPlace::First),
        (_, true, ..) => Some(GoalPlace::Last),
        (_, _, Some(goal), _) => Some(GoalPlace::Before(goal)),
        (_, _, _, Some(goal)) => Some(GoalPlace::After(goal)),
        _ => None,
    };
    let edit = GoalEdit {
        title: args.title,
        description,
        reached_when: args.reached_when,
        owner: args.owner,
        place,
        target_date: args.target_date,
        consumer: args.consumer,
    };
    let engine = crate::run_as::engine(dir, options)?;
    let goal = super::named(&engine, &args.goal, args.coordination)?;
    let goal = block_on(engine.goal_edit(&goal, edit))?;
    // Printed as `nxs goal show` prints it, with the tickets that serve the goal.
    let shown = block_on(engine.goal(&goal.id))?;
    Ok(Record::from(shown).by(Verb::Edit))
}
