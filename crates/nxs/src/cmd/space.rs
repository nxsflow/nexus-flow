//! `nxs space create-coordination [--name]`, `join-coordination <space id> | --default [--name]` and
//! `leave-coordination` (RFC 0001, "Creating and finding a space"; RFC 0009, "Creating it",
//! "Repositories in the space"), through the seam's `Engine::coordination_create`,
//! `coordination_join`, `coordination_join_default` and `coordination_leave`. `--default` joins the
//! account's default coordination (RFC 0014, "Where the board lives"), created when the device
//! holds none; a person's device only, refused otherwise with `default_needs_a_person`.
//!
//! Each prints `coordination`, the space created, joined or left; `written`, whether the run
//! wrote anything, the repository record or `nexus-flow.toml`; and `repository`, the checkout's
//! repository as `nxs repository list` prints it, or `null` after leaving a space that held no
//! record of it.

use std::path::Path;

use clap::{Args, Subcommand};
use nexus_flow_facade::{Coordination, DataDirError, Options, SpaceId};
use serde::Serialize;

use crate::block_on::block_on;
use crate::cmd::pretty::{fields, space};
use crate::cmd::repository::Row;
use crate::error::CliError;
use crate::output::{Render, Style};

/// The verbs of `nxs space`.
#[derive(Debug, Subcommand)]
pub enum SpaceCommand {
    /// Create a coordination space for a group of repositories, with this repository's record.
    #[command(name = "create-coordination")]
    Create(NameArgs),
    /// Join a coordination space this device holds, or with --default the account's default
    /// coordination, created when this device holds none: write this repository's record, and
    /// name the space in nexus-flow.toml.
    #[command(name = "join-coordination")]
    Join(JoinArgs),
    /// Leave the coordination space: mark this repository's record as left, and take the space
    /// out of nexus-flow.toml.
    #[command(name = "leave-coordination")]
    Leave,
}

/// The arguments of `nxs space create-coordination`.
#[derive(Debug, Args)]
pub struct NameArgs {
    /// The repository's short name in the group; by default the last path segment of the git
    /// remote origin, without .git.
    #[arg(long)]
    name: Option<String>,
}

/// The arguments of `nxs space join-coordination`.
#[derive(Debug, Args)]
pub struct JoinArgs {
    /// The coordination space's id, 32 lowercase hex digits.
    #[arg(required_unless_present = "default", conflicts_with = "default")]
    space: Option<SpaceId>,
    /// Join the account's default coordination, the one for repositories in no group, and create
    /// it when this device holds none; a person's device only. Sync first, so a default another
    /// device created is found.
    #[arg(long)]
    default: bool,
    /// The repository's short name in the group; by default the name its record has, else the
    /// last path segment of the git remote origin, without .git.
    #[arg(long)]
    name: Option<String>,
}

/// What the `nxs space` verbs print.
#[derive(Debug, Serialize)]
pub struct Printed {
    coordination: String,
    written: bool,
    repository: Option<Row>,
    #[serde(skip)]
    verb: Verb,
}

#[derive(Debug, Clone, Copy)]
enum Verb {
    Create,
    Join,
    Leave,
}

/// Runs `nxs space <verb>` in `dir`.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: SpaceCommand,
) -> Result<Printed, CliError> {
    let mut engine = crate::run_as::engine(dir, options)?;
    let (verb, report) = match command {
        SpaceCommand::Create(args) => (
            Verb::Create,
            block_on(engine.coordination_create(args.name.as_deref()))?,
        ),
        SpaceCommand::Join(args) => (
            Verb::Join,
            match args.space {
                Some(space) => block_on(engine.coordination_join(space, args.name.as_deref()))?,
                None => block_on(engine.coordination_join_default(args.name.as_deref()))?,
            },
        ),
        SpaceCommand::Leave => (Verb::Leave, block_on(engine.coordination_leave())?),
    };
    Ok(Printed::new(verb, report))
}

impl Printed {
    fn new(verb: Verb, report: Coordination) -> Self {
        Printed {
            coordination: report.coordination.to_string(),
            written: report.written,
            repository: report.repository.map(Row::from),
            verb,
        }
    }
}

impl Render for Printed {
    fn markdown(&self) -> String {
        let space = &self.coordination;
        let mut text = match (self.verb, self.written) {
            (Verb::Create, _) => format!(
                "- created the coordination space `{space}` and recorded it in `nexus-flow.toml`; commit the file\n"
            ),
            (Verb::Join, true) => format!(
                "- joined the coordination space `{space}` and recorded it in `nexus-flow.toml`; commit the file if it changed\n"
            ),
            (Verb::Join, false) => format!(
                "- `nexus-flow.toml` already names the coordination space `{space}`; nothing was written\n"
            ),
            (Verb::Leave, _) => format!(
                "- left the coordination space `{space}` and took it out of `nexus-flow.toml`; commit the file\n"
            ),
        };
        match (&self.repository, self.verb) {
            (Some(row), Verb::Leave) => text.push_str(&format!(
                "- the record of `{}`, its space `{}`, stays, marked as left\n",
                row.name, row.space
            )),
            (Some(row), _) => text.push_str(&format!(
                "- this repository is `{}` in it, its space `{}`\n",
                row.name, row.space
            )),
            (None, _) => text.push_str("- the space held no record of this repository\n"),
        }
        if let Verb::Create = self.verb {
            text.push_str(
                "- this device is the space's only admin: if it is lost, nobody can add or remove members again; add a second admin device\n",
            );
        }
        text
    }

    /// One `✓` line naming the space in full, this repository's record, and what to do next.
    fn pretty(&self, style: &Style) -> String {
        let id = &self.coordination;
        let (first, wrote) = match (self.verb, self.written) {
            (Verb::Create, _) => (
                style.ok(&format!("✓ created the coordination space {id}")),
                true,
            ),
            (Verb::Join, true) => (
                style.ok(&format!("✓ joined the coordination space {id}")),
                true,
            ),
            (Verb::Join, false) => (
                format!(
                    "○ nexus-flow.toml already names the coordination space {id}; nothing was written"
                ),
                false,
            ),
            (Verb::Leave, _) => (
                style.ok(&format!("✓ left the coordination space {id}")),
                true,
            ),
        };
        let mut text = format!("{first}\n\n");
        match &self.repository {
            Some(row) => {
                let name = if row.left {
                    format!("{}, left", row.name)
                } else {
                    row.name.clone()
                };
                text.push_str(&fields(
                    style,
                    &[("repository", name), ("space", space(style, &row.space))],
                ));
            }
            None => text.push_str(&format!(
                "{}\n",
                style.dim("the space held no record of this repository")
            )),
        }
        if wrote {
            text.push('\n');
        }
        if let Verb::Create = self.verb {
            text.push_str(
                &style.warning("this device is the space's only admin: add a second admin device"),
            );
        }
        if wrote {
            text.push_str(&style.hint("next", "git commit nexus-flow.toml"));
        }
        text
    }
}

#[cfg(test)]
mod tests;
