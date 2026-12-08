//! `nxs status` (RFC 0007, "Writing a note", "Public surfaces this RFC brings"): one noun and its
//! verbs, each through its `Engine` counterpart. `draft` gathers the facts a note is written from
//! through `Engine::status_draft`.

use std::path::Path;

use clap::Subcommand;
use nexus_flow_seam::{DataDirError, Options};

use crate::output::Format;
use crate::Outcome;

mod draft;

/// The verbs of `nxs status`.
#[derive(Debug, Subcommand)]
pub enum StatusCommand {
    /// Gather the facts of a note from the local copy: the period, the lines, the health.
    Draft(draft::DraftArgs),
}

/// Runs `nxs status <verb>` in `dir` and returns what it prints.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: StatusCommand,
    format: Format,
) -> Outcome {
    let printed = match command {
        StatusCommand::Draft(args) => draft::run(dir, options, args).map(|d| format.render(&d)),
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
