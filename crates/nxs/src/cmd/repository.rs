//! `nxs repository list` (RFC 0009, "Public surfaces this RFC brings"): the repository records of
//! the coordination space, through the seam's `Engine::repositories`, in name order, each as an
//! object with `name`, `space`, `left` and `ticket_link`, as every command that names a repository
//! prints it. `nxs repository set --ticket-link` sets the checkout's repository's ticket link
//! through `Engine::repository_set_ticket_link`, and prints the repository so (RFC 0014, "The
//! ticket link").

use std::path::Path;

use clap::{Args, Subcommand};
use nexus_flow_facade::{DataDirError, Options, Repository};
use serde::Serialize;

use crate::block_on::block_on;
use crate::cmd::pretty::space;
use crate::error::CliError;
use crate::output::{Format, Render, Style};

/// The verbs of `nxs repository`.
#[derive(Debug, Subcommand)]
pub enum RepositoryCommand {
    /// List the repositories of the coordination space, with their records.
    List,
    /// Set this repository's record in the coordination space.
    Set(SetArgs),
}

/// The arguments of `nxs repository set`.
#[derive(Debug, Args)]
pub struct SetArgs {
    /// The link to a ticket of this repository, an https:// URL with {ticket} where the key goes;
    /// an empty one clears it.
    #[arg(long, value_name = "url")]
    ticket_link: String,
}

/// A repository as `nxs` prints it.
#[derive(Debug, Serialize)]
pub struct Row {
    pub name: String,
    pub space: String,
    pub left: bool,
    pub ticket_link: Option<String>,
}

impl From<Repository> for Row {
    fn from(repository: Repository) -> Self {
        Row {
            name: repository.name,
            space: repository.space,
            left: repository.left,
            ticket_link: repository.ticket_link,
        }
    }
}

/// What `nxs repository list` prints.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct Listed(Vec<Row>);

/// Runs `nxs repository <verb>` in `dir`, and gives what it prints in `format`.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: RepositoryCommand,
    format: Format,
) -> Result<String, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    match command {
        RepositoryCommand::List => {
            let repositories = block_on(engine.repositories())?;
            Ok(format.render(&Listed(repositories.into_iter().map(Row::from).collect())))
        }
        RepositoryCommand::Set(args) => {
            let own = block_on(engine.repository())?;
            let set = block_on(engine.repository_set_ticket_link(&own, &args.ticket_link))?;
            Ok(format.render(&Row::from(set)))
        }
    }
}

impl Render for Row {
    fn markdown(&self) -> String {
        let link = self.ticket_link.as_deref().unwrap_or("none");
        format!(
            "- Name: {}\n- Space: `{}`\n- Left: {}\n- Ticket link: {link}\n",
            self.name, self.space, self.left
        )
    }
}

impl Render for Listed {
    fn markdown(&self) -> String {
        let mut text = String::from("| name | space | left |\n| --- | --- | --- |\n");
        for row in &self.0 {
            text.push_str(&format!(
                "| {} | `{}` | {} |\n",
                row.name, row.space, row.left
            ));
        }
        text
    }

    /// Each repository's name and a short space id, one that left dimmed so.
    fn pretty(&self, style: &Style) -> String {
        if self.0.is_empty() {
            return format!("{}\n", style.dim("no repositories"));
        }
        let rows: Vec<Vec<String>> = self
            .0
            .iter()
            .map(|row| {
                let mut cells = vec![row.name.clone(), space(style, &row.space)];
                if row.left {
                    cells.push(style.dim("left"));
                }
                cells
            })
            .collect();
        style.table(&rows)
    }
}

#[cfg(test)]
mod tests;
