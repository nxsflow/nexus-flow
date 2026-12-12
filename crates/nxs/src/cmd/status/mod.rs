//! `nxs status` (RFC 0007, "Writing a note", "Reading notes", "Public surfaces this RFC brings"):
//! one noun and its verbs, each through its `Engine` counterpart. `draft` gathers the facts a note
//! is written from through `Engine::status_draft`; `write` stores a note through
//! `Engine::status_write`; `list`, `show` and `waiting` read through `Engine::status_notes`,
//! `Engine::status_note` and `Engine::status_waiting`.

use std::io::Read;
use std::path::Path;

use clap::Subcommand;
use nexus_flow_facade::{DataDirError, Options};

use crate::output::Format;
use crate::Outcome;

mod draft;
mod note;
mod read;
mod write;

/// The verbs of `nxs status`.
#[derive(Debug, Subcommand)]
pub enum StatusCommand {
    /// Gather the facts of a note from the local copy: the period, the lines, the health.
    Draft(draft::DraftArgs),
    /// Store a note from a file or stdin, in the draft's shape; a note is never edited.
    Write(write::WriteArgs),
    /// List the notes, newest day first: the note of each day, or every note with --all.
    List(read::ListArgs),
    /// Print one note in full: the newest, the note of a date, or a note by its id.
    Show(read::ShowArgs),
    /// Print what waits for the owner now: the newest note's open waits lines and the owner's queue.
    Waiting(read::WaitingArgs),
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
        StatusCommand::List(args) => {
            read::list(dir, options, args).map(|l| (format.render(&l), None))
        }
        StatusCommand::Show(args) => {
            read::show(dir, options, args).map(|n| (format.render(&n), None))
        }
        StatusCommand::Waiting(args) => {
            read::waiting(dir, options, args).map(|w| (format.render(&w), None))
        }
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
