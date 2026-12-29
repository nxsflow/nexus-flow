//! `nxs factory` (RFC 0013, "Commands and the seam"). `install [--update]` (RFC 0006, "Installing
//! the shipped defaults") installs the factory's shipped defaults through the seam's
//! `Engine::factory_install`, and prints each shipped file's state and the factory's paths no
//! CODEOWNERS rule covers; it opens no database, so it needs no key store (NXS-300). `list`,
//! `show` and `history` read the factory space ([`factory_read`]); `propose`, `proposals`,
//! `proposal`, `decline` and `withdraw` handle the proposals to change a rule
//! ([`factory_proposal`]).

use std::io::Read;
use std::path::Path;

use clap::{Args, Subcommand};
use nexus_flow_facade::install::factory::Report;
use nexus_flow_facade::{DataDirError, Engine, Options};
use serde::Serialize;

use crate::cmd::init::checklist::{self, Row};
use crate::cmd::{factory_proposal, factory_read};
use crate::error::CliError;
use crate::output::{Format, Render, Style};
use crate::Outcome;

/// The subcommands of `nxs factory`.
#[derive(Debug, Subcommand)]
pub enum FactoryCommand {
    /// Write the factory's shipped defaults that are missing under factory/, and report CODEOWNERS gaps.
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
}

/// The flags of `nxs factory install`.
#[derive(Debug, Args)]
pub struct InstallArgs {
    /// Also replace a file that is still an earlier shipped default with the current one.
    #[arg(long)]
    update: bool,
}

/// What `nxs factory install` prints (RFC 0006, "Public surfaces this RFC brings").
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
        FactoryCommand::Install(args) => Engine::factory_install(dir, args.update)
            .map_err(CliError::from)
            .map(|r| format.render(&Install::from(r))),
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
