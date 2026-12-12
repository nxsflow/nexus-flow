//! `nxs status` (RFC 0007, "Writing a note", "Public surfaces this RFC brings"): one noun and its
//! verbs, each through its `Engine` counterpart. `draft` gathers the facts a note is written from
//! through `Engine::status_draft`; `write` stores a note through `Engine::status_write`.

use std::io::Read;
use std::path::Path;

use clap::Subcommand;
use nexus_flow_facade::{DataDirError, Options};

use crate::output::Format;
use crate::Outcome;

mod draft;
mod note;
mod write;

/// The verbs of `nxs status`.
#[derive(Debug, Subcommand)]
pub enum StatusCommand {
    /// Gather the facts of a note from the local copy: the period, the lines, the health.
    Draft(draft::DraftArgs),
    /// Store a note from a file or stdin, in the draft's shape; a note is never edited.
    Write(write::WriteArgs),
}

/// Runs `nxs status <verb>` in `dir` and returns what it prints.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: StatusCommand,
    format: Format,
    stdin: &mut dyn Read,
) -> Outcome {
    let printed = match command {
        StatusCommand::Draft(args) => {
            draft::run(dir, options, args).map(|d| (format.render(&d), None))
        }
        StatusCommand::Write(args) => write::run(dir, options, args, stdin)
            .map(|(note, warning)| (format.render(&note), warning)),
    };
    match printed {
        Ok((stdout, warning)) => Outcome {
            stdout: stdout.into_bytes(),
            stderr: warning
                .map(|w| format.warning(&w).into_bytes())
                .unwrap_or_default(),
            code: 0,
        },
        Err(e) => e.outcome(format),
    }
}
