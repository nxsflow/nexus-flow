//! `nxs ticket` (RFC 0002, "Commands, JSON and the seam"): one noun and a verb. `create` writes a
//! ticket through `Engine::ticket_create`, `work` links work to one through
//! `Engine::ticket_work`, `show` reads one through `Engine::ticket`, and all three print the
//! ticket as one record ([`record`]); `note` adds a note through `Engine::ticket_note` and prints
//! the note as `show` lists it.

use std::io::Read;
use std::path::Path;

use clap::Subcommand;
use nexus_flow_seam::{DataDirError, Options};

use crate::output::Format;
use crate::Outcome;

mod create;
mod note;
mod record;
mod show;
mod work;

/// The verbs of `nxs ticket`.
#[derive(Debug, Subcommand)]
pub enum TicketCommand {
    /// Create a ticket and mint its key; `-` reads the whole ticket as JSON from stdin.
    Create(Box<create::CreateArgs>),
    /// Add a note to a ticket; `-` reads its text from stdin. A note is never changed.
    Note(note::NoteArgs),
    /// Show one ticket, by key or object id.
    Show(show::ShowArgs),
    /// Link a PR, a branch or an artifact to a ticket, or update the link with the same URL or
    /// branch.
    Work(work::WorkArgs),
}

/// Runs `nxs ticket <verb>` in `dir`, with `stdin` for what `create` and `note` read from it.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: TicketCommand,
    format: Format,
    stdin: &mut dyn Read,
) -> Outcome {
    let printed = match command {
        TicketCommand::Create(args) => create::run(dir, options, *args, stdin).map(|c| match c {
            create::Created::Key(key) => format!("{key}\n"),
            create::Created::Ticket(record) => format.render(&*record),
        }),
        TicketCommand::Note(args) => {
            note::run(dir, options, args, stdin).map(|n| format.render(&n))
        }
        TicketCommand::Show(args) => show::run(dir, options, args).map(|r| format.render(&r)),
        TicketCommand::Work(args) => work::run(dir, options, args).map(|r| format.render(&r)),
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
