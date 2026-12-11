//! `nxs genesis copy` (RFC 0004, "GENESIS in the repository space", "Output"): runs the step from
//! git into the space through `Engine::genesis_copy` and prints what it did, with the body's
//! fields and without its text, and whether edits made in the space were written into the
//! working tree's file. `nxs sync` prints the same report under `genesis`.

use std::path::Path;

use nexus_flow_facade::{DataDirError, Genesis, GenesisCopied, Options};
use serde::Serialize;

use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::Render;

/// The path of GENESIS, as the report names it.
const PATH: &str = "factory/GENESIS.md";

/// What the step from git into the space prints, its keys in the RFC's order.
#[derive(Debug, Serialize)]
pub struct Report {
    space: &'static str,
    file: &'static str,
    path: &'static str,
    /// `null` when the space holds no GENESIS.
    genesis: Option<Fields>,
}

/// The body's fields, without its text.
#[derive(Debug, Serialize)]
struct Fields {
    commit: String,
    committed_at: String,
    subject: String,
    base: String,
    copied_at: String,
    author: String,
}

/// Runs the step for the repository at or above `dir`.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Result<Report, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    Ok(Report::from(&block_on(engine.genesis_copy())?))
}

impl From<&GenesisCopied> for Report {
    fn from(copied: &GenesisCopied) -> Self {
        Report {
            space: copied.space.as_str(),
            file: copied.file.as_str(),
            path: PATH,
            genesis: copied.genesis.as_ref().map(Fields::from),
        }
    }
}

impl From<&Genesis> for Fields {
    fn from(genesis: &Genesis) -> Self {
        Fields {
            commit: genesis.commit.clone(),
            committed_at: genesis.committed_at.clone(),
            subject: genesis.subject.clone(),
            base: genesis.base.clone(),
            copied_at: genesis.copied_at.clone(),
            author: genesis.author.clone(),
        }
    }
}

impl Render for Report {
    /// One line for the space, and one more when edits from the space were written into the
    /// working tree, so an agent is not surprised by a change it did not make (RFC 0004,
    /// "Output").
    fn markdown(&self) -> String {
        let written = match self.file {
            "written" => format!("- {PATH}: edits from the space written into the working tree\n"),
            "local_changes" => format!(
                "- {PATH}: the working tree changed a block the space changed too; that block was left as it is\n"
            ),
            _ => String::new(),
        };
        let space = match &self.genesis {
            Some(g) => format!(
                "- {PATH} in the space: {}, from `{}` ({})\n",
                self.space,
                g.commit.get(..12).unwrap_or(&g.commit),
                g.subject
            ),
            None => format!(
                "- {PATH} in the space: {}; the space holds no GENESIS\n",
                self.space
            ),
        };
        space + &written
    }
}
