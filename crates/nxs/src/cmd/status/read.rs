//! `nxs status list`, `show` and `waiting` (RFC 0007, "Reading notes"), through
//! `Engine::status_notes`, `Engine::status_note` and `Engine::status_waiting`. Each prints what
//! its counterpart returns: JSON by default, Markdown with `--md`, and the same local copy prints
//! the same bytes.
//!
//! - `list` prints `{ "notes": [ … ] }`, newest day first, each note in show's shape; with
//!   `--index` one row per note, and with `--md` the line `date · repository · health · headline
//!   · <n> waiting`.
//! - `show` prints one note in full: the newest by default, the note of a date, or a note by its
//!   object id.
//! - `waiting` prints `{ "waiting": [ … ] }`: each entry its `note` (`{ "id", "date" }`, or
//!   `null` for a ticket of the owner's queue that no line names), its `space`, and the line's
//!   fields. In Markdown, one bullet per entry, with the note's date or `owner's queue`.

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{DataDirError, NoteKey, Options, StatusFilter, WaitingItem};
use serde::Serialize;

use super::note::{bullet, IndexRow, Item, Note};
use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::Render;

/// The arguments of `nxs status list`.
#[derive(Debug, Args)]
pub struct ListArgs {
    /// Only the notes of this day or later.
    #[arg(long, value_name = "YYYY-MM-DD")]
    since: Option<String>,
    /// Only the notes of this day or earlier.
    #[arg(long, value_name = "YYYY-MM-DD")]
    until: Option<String>,
    /// At most this many notes; 30 by default.
    #[arg(long, value_name = "n")]
    limit: Option<usize>,
    /// Corrected notes too.
    #[arg(long)]
    all: bool,
    /// The notes of every space this member holds.
    #[arg(long)]
    all_spaces: bool,
    /// One row per note instead of the whole note.
    #[arg(long)]
    index: bool,
}

/// The arguments of `nxs status show`.
#[derive(Debug, Args)]
pub struct ShowArgs {
    /// A date, `YYYY-MM-DD`, or a note's object id; the newest note by default.
    #[arg(value_name = "date | id")]
    note: Option<String>,
}

/// The arguments of `nxs status waiting`.
#[derive(Debug, Args)]
pub struct WaitingArgs {
    /// What waits in every space this member holds.
    #[arg(long)]
    all_spaces: bool,
}

/// What `nxs status list` prints: the notes, or their rows with `--index`.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Listed {
    Notes { notes: Vec<Note> },
    Index { notes: Vec<IndexRow> },
}

impl Render for Listed {
    fn markdown(&self) -> String {
        match self {
            Listed::Notes { notes } => notes
                .iter()
                .map(Note::markdown)
                .collect::<Vec<_>>()
                .join("\n"),
            Listed::Index { notes } => notes.iter().map(IndexRow::line).collect(),
        }
    }
}

/// Lists the notes `args` selects.
pub fn list(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ListArgs,
) -> Result<Listed, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let notes = block_on(engine.status_notes(&StatusFilter {
        since: args.since,
        until: args.until,
        limit: args.limit,
        all: args.all,
        all_spaces: args.all_spaces,
        index: args.index,
    }))?;
    Ok(if args.index {
        Listed::Index {
            notes: notes.into_iter().map(IndexRow::from).collect(),
        }
    } else {
        Listed::Notes {
            notes: notes.into_iter().map(Note::from).collect(),
        }
    })
}

/// Shows the note `args` names.
pub fn show(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ShowArgs,
) -> Result<Note, CliError> {
    let key = match args.note {
        None => NoteKey::Newest,
        Some(text) if looks_like_a_date(&text) => NoteKey::Date(text),
        Some(text) => NoteKey::Id(text),
    };
    let engine = crate::run_as::engine(dir, options)?;
    Ok(Note::from(block_on(engine.status_note(&key))?))
}

/// A date as `show` reads it: `YYYY-MM-DD`, digits and dashes; an object id is 32 hex digits.
fn looks_like_a_date(text: &str) -> bool {
    text.len() == 10 && text.as_bytes()[4] == b'-' && text.as_bytes()[7] == b'-'
}

/// What `nxs status waiting` prints.
#[derive(Debug, Serialize)]
pub struct Waiting {
    waiting: Vec<Entry>,
}

#[derive(Debug, Serialize)]
struct Entry {
    note: Option<EntryNote>,
    space: String,
    #[serde(flatten)]
    item: Item,
}

#[derive(Debug, Serialize)]
struct EntryNote {
    id: String,
    date: String,
}

impl From<WaitingItem> for Entry {
    fn from(w: WaitingItem) -> Self {
        Entry {
            note: w.note.map(|n| EntryNote {
                id: n.id,
                date: n.date,
            }),
            space: w.space,
            item: Item::from(w.item),
        }
    }
}

impl Render for Waiting {
    /// One bullet per entry: its text, its label, and the date of its note, or `owner's queue`.
    fn markdown(&self) -> String {
        self.waiting
            .iter()
            .map(|e| {
                let from = e.note.as_ref().map_or("owner's queue", |n| n.date.as_str());
                format!("{} · {from}\n", bullet(&e.item))
            })
            .collect()
    }
}

/// What waits for the owner now.
pub fn waiting(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: WaitingArgs,
) -> Result<Waiting, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let waiting = block_on(engine.status_waiting(args.all_spaces))?;
    Ok(Waiting {
        waiting: waiting.into_iter().map(Entry::from).collect(),
    })
}
