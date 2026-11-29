//! `nxs goal` (RFC 0005, "Public surfaces this RFC brings"): one noun and a verb. `add` writes a
//! goal into the coordination space through `Engine::goal_add` and prints it as one record
//! ([`record`]).

use std::io::Read;
use std::path::Path;

use clap::Subcommand;
use nexus_flow_seam::{DataDirError, Options};

use crate::output::Format;
use crate::Outcome;

mod add;
mod record;

/// The verbs of `nxs goal`.
#[derive(Debug, Subcommand)]
pub enum GoalCommand {
    /// Add a goal to the coordination space: later, or in focus with --focus; a goal an agent
    /// adds is proposed.
    Add(add::AddArgs),
}

/// Runs `nxs goal <verb>` in `dir`, with `stdin` for a description read from it.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: GoalCommand,
    format: Format,
    stdin: &mut dyn Read,
) -> Outcome {
    let printed = match command {
        GoalCommand::Add(args) => add::run(dir, options, args, stdin).map(|r| format.render(&r)),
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
