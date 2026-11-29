//! `nxs decision` (RFC 0003, "Writing a decision", "Reading decisions", "Public surfaces this
//! RFC brings"): one noun and a verb, each through its `Engine` counterpart. `add` writes a
//! decision through `Engine::decision_add` and prints it in full ([`record`]), as `show` does.

use std::path::Path;

use clap::Subcommand;
use nexus_flow_seam::{DataDirError, Options};

use crate::output::Format;
use crate::Outcome;

mod add;
mod record;

/// The verbs of `nxs decision`.
#[derive(Debug, Subcommand)]
pub enum DecisionCommand {
    /// Write a decision with its topics, tickets and the decisions it supersedes.
    Add(Box<add::AddArgs>),
}

/// Runs `nxs decision <verb>` in `dir` and returns what it prints: the result on stdout, and
/// each warning as `warning: <text>` on stderr, in both formats.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: DecisionCommand,
    format: Format,
) -> Outcome {
    let printed = match command {
        DecisionCommand::Add(args) => {
            add::run(dir, options, *args).map(|(full, w)| (format.render(&full), w))
        }
    };
    match printed {
        Ok((stdout, warnings)) => Outcome {
            stdout: stdout.into_bytes(),
            stderr: warnings
                .iter()
                .map(|w| format!("warning: {w}\n"))
                .collect::<String>()
                .into_bytes(),
            code: 0,
        },
        Err(e) => e.outcome(format),
    }
}
