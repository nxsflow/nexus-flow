//! `nxs factory import [--base <ref>] [--check] [--skip <path> …]` (RFC 0013, "Migration";
//! NXS-639): reads the checkout's `factory/` from its base branch into the repository's factory
//! space through the seam's `engine.factory_import`, and prints what became of each file.
//! `--check` writes nothing and fails with `factory_import_differs` while a file's text is not
//! the space's, naming each; the switch uses it as its proof.

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{DataDirError, FactoryImport, FactoryImported, Options};
use serde::Serialize;

use crate::block_on::block_on;
use crate::error::{CliError, Kind};
use crate::output::Render;

/// The arguments of `nxs factory import`.
#[derive(Debug, Args)]
pub struct ImportArgs {
    /// The commit to read factory/ from; the base branch `[git] base` names when not given.
    #[arg(long, value_name = "ref")]
    base: Option<String>,
    /// Compare only: write nothing, and fail while a file differs from the space.
    #[arg(long)]
    check: bool,
    /// A file not to import, relative to factory/, such as roles/coordinator.md; repeatable.
    #[arg(long, value_name = "path")]
    skip: Vec<String>,
}

/// What `nxs factory import` prints.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Import {
    /// Every file of factory/ at the commit, with what became of it.
    Imported { commit: String, files: Vec<File> },
    /// How many files were compared, none differing, and the parts only the space holds.
    Checked {
        commit: String,
        checked: usize,
        differences: Vec<String>,
        space_only: Vec<String>,
    },
}

#[derive(Debug, Serialize)]
pub struct File {
    path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<String>,
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    proposal: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<&'static str>,
}

/// Runs `nxs factory import` with `args`.
pub fn import(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ImportArgs,
) -> Result<Import, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let report = block_on(engine.factory_import(args.base.as_deref(), args.check, &args.skip))?;
    Ok(match report {
        FactoryImport::Imported { commit, files } => Import::Imported {
            commit,
            files: files.into_iter().map(File::from).collect(),
        },
        FactoryImport::Checked {
            commit,
            checked,
            differences,
            space_only,
        } if differences.is_empty() => Import::Checked {
            commit,
            checked,
            differences,
            space_only,
        },
        FactoryImport::Checked {
            commit,
            differences,
            ..
        } => {
            return Err(CliError {
                kind: Kind::Factory("factory_import_differs"),
                msg: format!(
                    "the factory space does not hold the text of {} at commit {commit}; run nxs \
                     factory import, and accept or decline the proposals it writes",
                    differences.join(", ")
                ),
            })
        }
    })
}

impl From<FactoryImported> for File {
    fn from(f: FactoryImported) -> Self {
        File {
            path: f.path,
            target: f.target,
            state: f.state.as_str(),
            proposal: f.proposal,
            note: f.note,
        }
    }
}

impl Render for Import {
    fn markdown(&self) -> String {
        match self {
            Import::Imported { commit, files } => {
                let mut out = format!(
                    "factory/ at {commit}:\n\n| File | Part | State | Proposal |\n| --- | --- | --- | --- |\n"
                );
                for f in files {
                    out.push_str(&format!(
                        "| {} | {} | {} | {} |\n",
                        f.path,
                        f.target.as_deref().unwrap_or(""),
                        f.state,
                        f.proposal.as_deref().unwrap_or("")
                    ));
                }
                out
            }
            Import::Checked {
                commit,
                checked,
                space_only,
                ..
            } => {
                let mut out = format!(
                    "The factory space holds the text of all {checked} files of factory/ at {commit}.\n"
                );
                if !space_only.is_empty() {
                    out.push_str(&format!(
                        "Only the space holds: {}.\n",
                        space_only.join(", ")
                    ));
                }
                out
            }
        }
    }
}
