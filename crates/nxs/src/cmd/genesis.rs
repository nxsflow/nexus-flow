//! `nxs genesis create [--update]` (RFC 0004, "Installing the template"): writes
//! `factory/GENESIS.md` from the template through the seam, only where the path is free, installs
//! the guide, and prints the report with the CODEOWNERS check. It opens no database. A GENESIS git still tracks is refused: the report goes
//! to stdout as always, the error naming the file to stderr, and the exit code is 1.

use std::path::Path;

use clap::{Args, Subcommand};
use nexus_flow_facade::genesis::{FileReport, GenesisError, Report, PATH};
use nexus_flow_facade::install::codeowners;
use nexus_flow_facade::{DataDirError, Engine, Options, Problem, RootError};
use serde::Serialize;

use crate::cmd::factory::list;
use crate::cmd::init::checklist::{self, Mark, Row};
use crate::error::{CliError, Kind};
use crate::output::{Format, Render, Style};
use crate::Outcome;

/// The subcommands of `nxs genesis`.
#[derive(Debug, Subcommand)]
pub enum GenesisCommand {
    /// Write factory/GENESIS.md from the template where none exists; never overwrite one.
    Create(CreateArgs),
    /// Write the base branch's factory/GENESIS.md into the repository space, as changes.
    Copy,
}

/// The flags of `nxs genesis create`.
#[derive(Debug, Args)]
pub struct CreateArgs {
    /// Update the guide where it is an earlier shipped version; never touches GENESIS.md.
    #[arg(long)]
    update: bool,
}

/// What `nxs genesis create` prints (RFC 0004, "Output"), its keys in the RFC's order.
#[derive(Debug, Serialize)]
pub struct Create {
    files: Vec<File>,
    /// `null` when the repository has no CODEOWNERS file.
    codeowners: Option<Codeowners>,
}

/// The CODEOWNERS file found, and the paths no rule in it covers.
#[derive(Debug, Serialize)]
struct Codeowners {
    file: String,
    uncovered: Vec<String>,
}

/// One file of the report.
#[derive(Debug, Serialize)]
struct File {
    path: String,
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    found: Option<String>,
}

/// Runs `nxs genesis <command>` in `dir`, printed in `format`. Only `copy` opens the database.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: GenesisCommand,
    format: Format,
) -> Outcome {
    let args = match command {
        GenesisCommand::Create(args) => args,
        GenesisCommand::Copy => {
            return match crate::cmd::genesis_copy::run(dir, options) {
                Ok(report) => Outcome {
                    stdout: format.render(&report).into_bytes(),
                    stderr: Vec::new(),
                    code: 0,
                },
                Err(e) => e.outcome(format),
            }
        }
    };
    let report = match Engine::genesis_create(dir, args.update) {
        Ok(report) => report,
        Err(e) => return CliError::from(e).outcome(format),
    };
    let stdout = format.render(&Create::from(&report)).into_bytes();
    refused_unless_written(&report, stdout, format)
}

/// The outcome of a command that ran GENESIS's create, printing `stdout` in `format`: when
/// `report` is refused, the error naming GENESIS goes to stderr and the exit code is 1. In the
/// pretty format the error is the three-line layout, with `git restore` as what to do.
pub fn refused_unless_written(report: &Report, stdout: Vec<u8>, format: Format) -> Outcome {
    if report.is_refused() {
        let stderr = match format {
            Format::Pretty(style) => style.error(
                Kind::Conflict.as_str(),
                &format!(
                    "{PATH} is missing from the working tree but git still tracks it; nothing was written; run git restore {PATH}"
                ),
            ),
            Format::Json | Format::Md => format!(
                "error: {PATH} is missing from the working tree but git still tracks it; nothing was written. Restore it from git, such as with `git checkout -- {PATH}` or `git restore {PATH}`\n"
            ),
        };
        return Outcome {
            stdout,
            stderr: stderr.into_bytes(),
            code: 1,
        };
    }
    Outcome {
        stdout,
        stderr: Vec::new(),
        code: 0,
    }
}

impl From<&Report> for Create {
    fn from(report: &Report) -> Self {
        Create {
            files: report.files.iter().map(File::from).collect(),
            codeowners: report.codeowners.as_ref().map(Codeowners::from),
        }
    }
}

impl From<&codeowners::Report> for Codeowners {
    fn from(report: &codeowners::Report) -> Self {
        Codeowners {
            file: report.file.clone(),
            uncovered: report.uncovered.clone(),
        }
    }
}

impl From<&FileReport> for File {
    fn from(file: &FileReport) -> Self {
        File {
            path: file.path.clone(),
            state: file.state.as_str(),
            found: file.found.clone(),
        }
    }
}

impl Render for Create {
    fn markdown(&self) -> String {
        let mut text: String = self.files.iter().map(File::markdown).collect();
        text.push_str(&match &self.codeowners {
            None => format!(
                "- CODEOWNERS: there is no CODEOWNERS file, so no rule sends a change of `{PATH}` to the owner\n"
            ),
            Some(c) if c.uncovered.is_empty() => {
                format!("- CODEOWNERS: `{}` covers `{PATH}`\n", c.file)
            }
            Some(c) => {
                let uncovered: Vec<_> = c.uncovered.iter().map(|p| format!("`{p}`")).collect();
                format!(
                    "- CODEOWNERS: no rule in `{}` covers {}; add one so that its changes come back to the owner\n",
                    c.file,
                    uncovered.join(", ")
                )
            }
        });
        text
    }

    /// GENESIS's lines of `nxs init`'s checklist (NXS-332, card B7).
    fn pretty(&self, style: &Style) -> String {
        let codeowners = self
            .codeowners()
            .map(|(file, paths)| (file, paths.to_vec()));
        checklist::print(
            &[self.row(), checklist::codeowners(codeowners, PATH)],
            style,
        )
    }
}

impl Create {
    /// GENESIS's line of `nxs init`'s checklist: a GENESIS git tracks but the tree lacks, or the
    /// files written and filling in GENESIS.
    pub fn row(&self) -> Row {
        if self.files.iter().any(|f| f.state == "tracked") {
            return Row::new(
                Mark::Warning,
                "genesis",
                format!("{PATH} is missing but tracked in git"),
            )
            .then(format!("git restore {PATH}"));
        }
        let written: Vec<String> = self
            .files
            .iter()
            .filter(|f| matches!(f.state, "written" | "updated"))
            .map(|f| f.path.clone())
            .collect();
        let next = if written.iter().any(|p| p == PATH) {
            format!("fill in {PATH}")
        } else {
            "commit factory/".to_owned()
        };
        checklist::written("genesis", written, &next)
    }

    /// The CODEOWNERS file and the paths it leaves uncovered; `None` without one.
    pub fn codeowners(&self) -> Option<(&str, &[String])> {
        self.codeowners
            .as_ref()
            .map(|c| (c.file.as_str(), c.uncovered.as_slice()))
    }

    /// The report in one Markdown line, as `nxs init --md` prints it: the files written, a
    /// GENESIS that was not written because git tracks it, and whether CODEOWNERS covers GENESIS.
    pub fn summary(&self) -> String {
        let written = list(
            self.files
                .iter()
                .filter(|f| f.state == "written")
                .map(|f| &f.path),
        );
        let genesis_written = self
            .files
            .iter()
            .any(|f| f.path == PATH && f.state == "written");
        let mut line = match written {
            Some(written) if genesis_written => {
                format!("- `nxs genesis create` wrote {written}; fill in GENESIS and commit them")
            }
            Some(written) => format!("- `nxs genesis create` wrote {written}"),
            None => "- `nxs genesis create` wrote nothing".to_owned(),
        };
        if self.files.iter().any(|f| f.state == "tracked") {
            line.push_str(&format!(
                "; `{PATH}` is missing here but tracked in git, so nothing was written there; restore it from git"
            ));
        }
        line.push_str(&match &self.codeowners {
            None => format!(
                "; there is no CODEOWNERS file, so no rule sends a change of `{PATH}` to the owner"
            ),
            Some(c) => match list(c.uncovered.iter()) {
                None => format!("; `{}` covers `{PATH}`", c.file),
                Some(uncovered) => format!(
                    "; no rule in `{}` covers {uncovered}; add one so that its changes come back to the owner",
                    c.file
                ),
            },
        });
        line.push('\n');
        line
    }
}

impl File {
    /// The file's line in the Markdown report.
    fn markdown(&self) -> String {
        let path = &self.path;
        if path != PATH {
            let what = match self.state {
                "written" => "written: the current guide; commit it",
                "current" => "current: the current guide, so nothing was done",
                "older_default" => {
                    "older_default: an earlier shipped guide, left as it is; `--update` replaces it"
                }
                "updated" => "updated: replaced by the current guide; commit it",
                "team" => "team: the team changed it, so it was left as it is",
                "retired" => "retired: nexus-flow no longer ships it, so it was left as it is",
                state => state,
            };
            return format!("- `{path}`: {what}\n");
        }
        let what = match (self.state, &self.found) {
            ("written", _) => "written from the template; fill it in and commit it".to_owned(),
            ("team", Some(found)) => format!("team: `{found}` is there, so nothing was written"),
            ("team", None) => "team: it is there, so nothing was written".to_owned(),
            ("tracked", _) => {
                "tracked: missing here but tracked in git, so nothing was written; restore it from git"
                    .to_owned()
            }
            (state, _) => state.to_owned(),
        };
        format!("- `{path}`: {what}\n")
    }
}

impl From<GenesisError> for CliError {
    fn from(e: GenesisError) -> Self {
        CliError {
            kind: genesis_kind(&e),
            msg: e.to_string(),
        }
    }
}

/// The stable code of an error of GENESIS's create, from `nxs genesis create` or `nxs init`.
pub fn genesis_kind(e: &GenesisError) -> Kind {
    match e {
        GenesisError::Root(RootError::NotFound { .. }) => Kind::NoWorkspace,
        GenesisError::Root(_) => Kind::Validation,
        GenesisError::Config(config) => match config.problem {
            Problem::Io { .. } => Kind::Io,
            _ => Kind::Validation,
        },
        // An unreadable shipped list is a bug in this release, read from nxs's own bytes.
        GenesisError::Io { .. } | GenesisError::Git(_) | GenesisError::Shipped(_) => Kind::Io,
    }
}
