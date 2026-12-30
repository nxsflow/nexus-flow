//! `nxs goal add` (RFC 0005, "Public surfaces this RFC brings"; RFC 0013, "Goals"), through the
//! seam's `Engine::goal_add`: it writes the goal into the repository space, or with
//! `--coordination --consumer <repository>` into the coordination space, mints its key there,
//! writes the goal in one change and prints it as `nxs goal show` prints one; for a person the
//! first line names the space it wrote to. `--contributor <repository>`, once per repository,
//! names a coordination goal's likely contributors. `--focus` puts it into focus last, or next
//! to a goal in focus with `--before` or `--after`; only a person's device may.
//!
//! The description comes from `--description`, from `--description-file`, or from stdin when
//! either is `-`.

use std::io::Read;
use std::path::{Path, PathBuf};

use clap::Args;
use nexus_flow_facade::{DataDirError, GoalPlace, NewGoal, Options};

use super::record::{Record, Verb};
use crate::block_on::block_on;
use crate::error::{CliError, Kind};

/// The arguments of `nxs goal add`. The title is checked by the store.
#[derive(Debug, Args)]
pub struct AddArgs {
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
    /// The day it is due, YYYY-MM-DD.
    #[arg(long, value_name = "YYYY-MM-DD")]
    target_date: Option<String>,
    /// Who answers for it: member:<member id> or account:<account fingerprint>.
    #[arg(long, value_name = "identity")]
    owner: Option<String>,
    /// Put it into focus, last in the order unless --before or --after places it.
    #[arg(long)]
    focus: bool,
    /// Place it right before this goal in focus, by key or object id.
    #[arg(
        long,
        value_name = "goal",
        requires = "focus",
        conflicts_with = "after"
    )]
    before: Option<String>,
    /// Place it right after this goal in focus, by key or object id.
    #[arg(long, value_name = "goal", requires = "focus")]
    after: Option<String>,
    /// Add it to the coordination space, for the group, instead of the repository space.
    #[arg(long)]
    coordination: bool,
    /// The repository a coordination goal serves, by its name in the coordination space.
    #[arg(long, value_name = "repository")]
    consumer: Option<String>,
    /// A repository that likely contributes to a coordination goal, by its name in the
    /// coordination space; repeat it for several.
    #[arg(long, value_name = "repository")]
    contributor: Vec<String>,
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: AddArgs,
    stdin: &mut dyn Read,
) -> Result<Record, CliError> {
    let description = match (args.description, args.description_file) {
        (Some(text), _) if text == "-" => Some(read_stdin(stdin)?),
        (Some(text), _) => Some(text),
        (None, Some(path)) if path.as_os_str() == "-" => Some(read_stdin(stdin)?),
        (None, Some(path)) => Some(read_file(&dir.join(path))?),
        (None, None) => None,
    };
    let focus = args.focus.then_some(match (args.before, args.after) {
        (Some(goal), _) => GoalPlace::Before(goal),
        (None, Some(goal)) => GoalPlace::After(goal),
        (None, None) => GoalPlace::Last,
    });
    let goal = NewGoal {
        title: args.title.unwrap_or_default(),
        description,
        reached_when: args.reached_when,
        owner: args.owner,
        focus,
        target_date: args.target_date,
        coordination: args.coordination,
        consumer: args.consumer,
        contributors: args.contributor,
    };
    let engine = crate::run_as::engine(dir, options)?;
    let added = block_on(engine.goal_add(goal))?;
    Ok(Record::from(added).by(Verb::Add))
}

pub(super) fn read_stdin(stdin: &mut dyn Read) -> Result<String, CliError> {
    let mut text = String::new();
    stdin.read_to_string(&mut text).map_err(|e| CliError {
        kind: Kind::Io,
        msg: format!("stdin cannot be read as UTF-8 text: {e}"),
    })?;
    Ok(text)
}

pub(super) fn read_file(path: &Path) -> Result<String, CliError> {
    std::fs::read_to_string(path).map_err(|e| CliError {
        kind: Kind::Io,
        msg: format!(
            "the description file {} cannot be read: {e}",
            path.display()
        ),
    })
}
