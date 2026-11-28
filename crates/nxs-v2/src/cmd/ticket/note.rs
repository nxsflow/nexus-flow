//! `nxs ticket note <key> <text | -> [--reply-to <note id>]` (RFC 0002, "Notes"), through the
//! seam's `Engine::ticket_note`: it adds an append-only note to the ticket, in one change, and
//! prints the note as `nxs ticket show` lists it. `-` reads the note's text from stdin. No verb
//! or flag of `nxs ticket` changes a note once it is written.

use std::io::Read;
use std::path::Path;

use clap::Args;
use nexus_flow_seam::{DataDirError, Engine, NewNote, Options};

use super::record::NoteRow;
use crate::block_on::block_on;
use crate::error::{CliError, Kind};

/// The arguments of `nxs ticket note`.
#[derive(Debug, Args)]
pub struct NoteArgs {
    /// The ticket's key, such as ka.42, or its object id.
    key: String,
    /// The note's text, Markdown; `-` reads it from stdin.
    #[arg(value_name = "text | -")]
    text: String,
    /// The id of the note it answers, a note of the same ticket.
    #[arg(long, value_name = "note id")]
    reply_to: Option<String>,
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: NoteArgs,
    stdin: &mut dyn Read,
) -> Result<NoteRow, CliError> {
    let body = if args.text == "-" {
        let mut text = String::new();
        stdin.read_to_string(&mut text).map_err(|e| CliError {
            kind: Kind::Io,
            msg: format!("stdin cannot be read as UTF-8 text: {e}"),
        })?;
        text
    } else {
        args.text
    };
    let engine = block_on(Engine::open_with(dir, options()?))?;
    let note = block_on(engine.ticket_note(NewNote {
        ticket: args.key,
        body,
        reply_to: args.reply_to,
    }))?;
    Ok(note.into())
}
