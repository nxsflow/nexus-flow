//! `nxs prime` (RFC 0003, "`nxs prime`"): what a session reads before it starts. Its decisions
//! part is the index of the decisions in force, through `Engine::rules_in_force`: the lines
//! `nxs decision list --current` prints, under the key `decisions` in JSON and the heading
//! "Decisions in force" in Markdown. It reads the local copy only, does not sync, and writes no
//! file. The other parts of prime, such as the session's ticket, are not designed yet, so it
//! prints only this one.

use std::path::Path;

use nexus_flow_seam::{DataDirError, Options};
use serde::Serialize;

use super::decision::list::index;
use super::decision::record::{Line, List};
use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::{Render, Style};

/// What `nxs prime` prints: `{ "decisions": [ … ] }` in JSON, as `nxs decision list --current`
/// prints it, and in Markdown its index lines under the heading "Decisions in force".
#[derive(Debug, Serialize)]
pub struct Prime {
    #[serde(flatten)]
    decisions: List<Line>,
}

impl Render for Prime {
    fn markdown(&self) -> String {
        let lines = self.decisions.markdown();
        if lines.is_empty() {
            return "# Decisions in force\n".to_owned();
        }
        format!("# Decisions in force\n\n{lines}")
    }

    /// The decisions in force as `nxs decision list --current` prints them for a person.
    fn pretty(&self, style: &Style) -> String {
        self.decisions.pretty(style)
    }
}

/// Reads the decisions in force from the local copy.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Result<Prime, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let rules = block_on(engine.rules_in_force())?;
    Ok(Prime {
        decisions: index(&engine, rules)?,
    })
}
