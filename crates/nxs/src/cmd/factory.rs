//! `nxs factory` (RFC 0013, "Commands and the seam"). `install [--update]` (RFC 0013, "Installing
//! the shipped defaults") installs the factory's shipped defaults into the repository's factory
//! space through the seam's `engine.factory_install`, and the merge gate's workflow into
//! `.github/workflows/`, and prints each part's and the workflow's state; it writes into the
//! factory space, so it runs on a person's device. [`Install`] is the report of the install into
//! `factory/` that `nxs init` still runs, which `nxs prime` reads until it reads the space. `list`,
//! `show` and `history` read the factory space ([`factory_read`]); `propose`, `proposals`,
//! `proposal`, `decline` and `withdraw` handle the proposals to change a rule
//! ([`factory_proposal`]). `copies` handles pm's copies of the rules in its sessions' spaces
//! ([`factory_copies`]), `export` writes the texts as files ([`factory_export`]), and `import`
//! reads them from the base branch ([`factory_import`]).

use std::io::Read;
use std::path::Path;

use clap::{Args, Subcommand};
use nexus_flow_facade::install::factory::Report;
use nexus_flow_facade::install::space;
use nexus_flow_facade::{DataDirError, Options};
use serde::Serialize;

use crate::block_on::block_on;
use crate::cmd::init::checklist::{self, Mark, Row};
use crate::cmd::{factory_copies, factory_export, factory_import, factory_proposal, factory_read};
use crate::error::CliError;
use crate::output::{Format, Render, Style};
use crate::Outcome;

/// The subcommands of `nxs factory`.
#[derive(Debug, Subcommand)]
pub enum FactoryCommand {
    /// Write the factory's shipped defaults that are missing into the factory space, and the merge gate's workflow.
    Install(InstallArgs),
    /// Print every part of the factory space, with its version, last change and open proposal.
    List,
    /// Print one text of the factory space, or an earlier version with --at.
    Show(factory_read::ShowArgs),
    /// Print the changes of one part, newest first.
    History(factory_read::HistoryArgs),
    /// Propose a change to a rule, for a person to accept.
    Propose(factory_proposal::ProposeArgs),
    /// List the proposals, oldest first.
    Proposals(factory_proposal::ProposalsArgs),
    /// Print one proposal, with its diff against the text as it stands.
    Proposal(factory_proposal::KeyArgs),
    /// Decline an open proposal, with the reason; a person's device only.
    Decline(factory_proposal::DeclineArgs),
    /// Withdraw an open proposal you made.
    Withdraw(factory_proposal::KeyArgs),
    /// Accept an open proposal, merging it into its rule; a person's device only.
    Accept(factory_proposal::KeyArgs),
    /// Write a rule directly, with the reason; a person's device only.
    Edit(factory_proposal::EditArgs),
    /// List pm's copies of the rules in its sessions' spaces, write new ones, or check them.
    Copies(factory_copies::CopiesArgs),
    /// Write every text of the factory space as files into a directory, never read back.
    Export(factory_export::ExportArgs),
    /// Read factory/ from the base branch into the factory space, or check it.
    Import(factory_import::ImportArgs),
}

/// The flags of `nxs factory install`.
#[derive(Debug, Args)]
pub struct InstallArgs {
    /// Also replace a part that is still an earlier shipped default with the current one.
    #[arg(long)]
    update: bool,
}

/// What `nxs factory install` prints (RFC 0013, "Installing the shipped defaults").
#[derive(Debug, Serialize)]
pub struct SpaceInstall {
    /// Each shipped part, ordered bytewise.
    parts: Vec<PartState>,
    /// The merge gate's workflow.
    files: Vec<File>,
}

#[derive(Debug, Serialize)]
struct PartState {
    part: String,
    state: &'static str,
}

impl From<&space::Report> for SpaceInstall {
    fn from(report: &space::Report) -> Self {
        SpaceInstall {
            parts: report
                .parts
                .iter()
                .map(|p| PartState {
                    part: p.part.clone(),
                    state: p.state.as_str(),
                })
                .collect(),
            files: report
                .files
                .iter()
                .map(|f| File {
                    path: f.path.clone(),
                    state: f.state.as_str(),
                })
                .collect(),
        }
    }
}

impl SpaceInstall {
    /// The factory space's line of `nxs init`'s checklist: the parts written into it, and the
    /// merge gate's workflow, the one file to commit.
    pub fn row(&self) -> Row {
        let written = |state: &str| matches!(state, "written" | "updated");
        let parts: Vec<String> = self
            .parts
            .iter()
            .filter(|p| written(p.state))
            .map(|p| p.part.clone())
            .collect();
        let files: Vec<String> = self
            .files
            .iter()
            .filter(|f| written(f.state))
            .map(|f| f.path.clone())
            .collect();
        let name = "factory space";
        let what = match (parts.is_empty(), files.is_empty()) {
            (true, true) => return Row::new(Mark::Done, name, "nothing written"),
            (false, true) => format!(
                "{} written",
                crate::cmd::pretty::count(parts.len(), "part", "parts")
            ),
            (true, false) => "the workflow written".to_owned(),
            (false, false) => format!(
                "{} and the workflow written",
                crate::cmd::pretty::count(parts.len(), "part", "parts")
            ),
        };
        let row = Row::new(Mark::Done, name, what);
        let row = match files.first() {
            Some(file) => row.then(format!("commit {file}")),
            None => row,
        };
        row.listing(parts.into_iter().chain(files).collect())
    }
}

impl SpaceInstall {
    /// The report in one Markdown line, as `nxs init --md` prints it: the parts written into the
    /// factory space, and the workflow.
    pub fn summary(&self) -> String {
        let parts = list(
            self.parts
                .iter()
                .filter(|p| p.state == "written")
                .map(|p| &p.part),
        );
        let mut line = match parts {
            Some(parts) => format!("- `nxs factory install` wrote {parts} into the factory space"),
            None => "- `nxs factory install` wrote no part into the factory space".to_owned(),
        };
        if let Some(file) = self.files.iter().find(|f| f.state == "written") {
            line.push_str(&format!(", and `{}`; commit it", file.path));
        }
        line.push('\n');
        line
    }
}

impl Render for SpaceInstall {
    fn markdown(&self) -> String {
        let parts = self
            .parts
            .iter()
            .map(|p| format!("- `{}`: {}\n", p.part, p.state));
        let files = self
            .files
            .iter()
            .map(|f| format!("- `{}`: {}\n", f.path, f.state));
        parts.chain(files).collect()
    }

    fn pretty(&self, style: &Style) -> String {
        checklist::print(&[self.row()], style)
    }
}

/// What `nxs init` prints of the install into `factory/` (RFC 0006), which `nxs prime` reads
/// until it reads the factory space.
#[derive(Debug, Serialize)]
pub struct Install {
    /// Each shipped file, ordered by path bytewise.
    files: Vec<File>,
    /// The CODEOWNERS file and the paths it leaves uncovered; `null` without one.
    codeowners: Option<Codeowners>,
}

#[derive(Debug, Serialize)]
struct File {
    path: String,
    state: &'static str,
}

#[derive(Debug, Serialize)]
struct Codeowners {
    file: String,
    uncovered: Vec<String>,
}

/// Runs `nxs factory <command>` in `dir` and returns what it prints.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: FactoryCommand,
    format: Format,
    stdin: &mut dyn Read,
) -> Outcome {
    let printed = match command {
        FactoryCommand::Install(args) => {
            install(dir, options, args.update).map(|r| format.render(&SpaceInstall::from(&r)))
        }
        FactoryCommand::List => factory_read::list(dir, options).map(|r| format.render(&r)),
        FactoryCommand::Show(args) => {
            factory_read::show(dir, options, args).map(|r| format.render(&r))
        }
        FactoryCommand::History(args) => {
            factory_read::history(dir, options, args).map(|r| format.render(&r))
        }
        FactoryCommand::Propose(args) => {
            factory_proposal::propose(dir, options, args, stdin).map(|r| format.render(&r))
        }
        FactoryCommand::Proposals(args) => {
            factory_proposal::proposals(dir, options, args).map(|r| format.render(&r))
        }
        FactoryCommand::Proposal(args) => {
            factory_proposal::proposal(dir, options, args).map(|r| format.render(&r))
        }
        FactoryCommand::Decline(args) => {
            factory_proposal::decline(dir, options, args).map(|r| format.render(&r))
        }
        FactoryCommand::Withdraw(args) => {
            factory_proposal::withdraw(dir, options, args).map(|r| format.render(&r))
        }
        FactoryCommand::Accept(args) => {
            factory_proposal::accept(dir, options, args).map(|r| format.render(&r))
        }
        FactoryCommand::Edit(args) => {
            factory_proposal::edit(dir, options, args, stdin).map(|r| format.render(&r))
        }
        FactoryCommand::Copies(args) => {
            factory_copies::copies(dir, options, args).map(|r| format.render(&r))
        }
        FactoryCommand::Export(args) => {
            factory_export::export(dir, options, args).map(|r| format.render(&r))
        }
        FactoryCommand::Import(args) => {
            factory_import::import(dir, options, args).map(|r| format.render(&r))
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

/// Installs the shipped defaults into the factory space of the repository at or above `dir`.
fn install(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    update: bool,
) -> Result<space::Report, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    Ok(block_on(engine.factory_install(Some(dir), update))?)
}

impl From<Report> for Install {
    fn from(report: Report) -> Self {
        Install::from(&report)
    }
}

impl From<&Report> for Install {
    fn from(report: &Report) -> Self {
        Install {
            files: report
                .files
                .iter()
                .map(|f| File {
                    path: f.path.clone(),
                    state: f.state.as_str(),
                })
                .collect(),
            codeowners: report.codeowners.as_ref().map(|c| Codeowners {
                file: c.file.clone(),
                uncovered: c.uncovered.clone(),
            }),
        }
    }
}

impl Install {
    /// The factory's line of `nxs init`'s checklist: the files written, and committing them.
    pub fn row(&self) -> Row {
        let written = self
            .files
            .iter()
            .filter(|f| matches!(f.state, "written" | "updated"))
            .map(|f| f.path.clone())
            .collect();
        checklist::written("factory", written, "commit factory/")
    }

    /// The CODEOWNERS file and the factory's paths it leaves uncovered; `None` without one.
    pub fn codeowners(&self) -> Option<(&str, &[String])> {
        self.codeowners
            .as_ref()
            .map(|c| (c.file.as_str(), c.uncovered.as_slice()))
    }

    /// The report in one Markdown line, as `nxs init --md` prints it: the files written, and
    /// the factory's paths no CODEOWNERS rule covers.
    pub fn summary(&self) -> String {
        let written = list(
            self.files
                .iter()
                .filter(|f| f.state == "written")
                .map(|f| &f.path),
        );
        let mut line = match written {
            Some(written) => format!("- `nxs factory install` wrote {written}; commit them"),
            None => "- `nxs factory install` wrote nothing".to_owned(),
        };
        match &self.codeowners {
            None => line.push_str(
                "; there is no CODEOWNERS file, so no code owner reviews a change to the factory's files",
            ),
            Some(c) => match list(c.uncovered.iter()) {
                None => line.push_str(&format!(
                    "; `{}` gives each of the factory's files a code owner",
                    c.file
                )),
                Some(uncovered) => line.push_str(&format!(
                    "; `{}` gives no code owner to {uncovered}",
                    c.file
                )),
            },
        }
        line.push('\n');
        line
    }
}

/// `paths` in backticks, joined by commas; `None` when there are none.
pub fn list<'a>(paths: impl Iterator<Item = &'a String>) -> Option<String> {
    let paths: Vec<_> = paths.map(|p| format!("`{p}`")).collect();
    (!paths.is_empty()).then(|| paths.join(", "))
}

impl Render for Install {
    fn markdown(&self) -> String {
        let mut out: String = self
            .files
            .iter()
            .map(|f| format!("- `{}`: {}\n", f.path, f.state))
            .collect();
        match &self.codeowners {
            None => out.push_str(
                "\nNo CODEOWNERS file: no code owner reviews a change to the factory's files.\n",
            ),
            Some(c) if c.uncovered.is_empty() => out.push_str(&format!(
                "\n`{}` gives every file above a code owner.\n",
                c.file
            )),
            Some(c) => {
                out.push_str(&format!("\n`{}` gives no code owner to:\n\n", c.file));
                for path in &c.uncovered {
                    out.push_str(&format!("- `{path}`\n"));
                }
            }
        }
        out
    }

    /// The factory's lines of `nxs init`'s checklist (NXS-332, card B7).
    fn pretty(&self, style: &Style) -> String {
        let codeowners = self
            .codeowners()
            .map(|(file, paths)| (file, paths.to_vec()));
        checklist::print(
            &[self.row(), checklist::codeowners(codeowners, "factory/")],
            style,
        )
    }
}
