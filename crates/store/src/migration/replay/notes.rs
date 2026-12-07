//! The move's write of a v1 note (RFC 0008, "What each change writes", "Redacted notes"). A note
//! is a `ticketsNote` of its item's ticket, with `createdAt` and `createdBy` from its op, and it
//! dates no ticket, as a note written in v2 does not. A redacted note's text is never written: the
//! note is created deleted, with an empty body, so that what someone took back is not copied into
//! every member's log, where NoCentralDB could not erase it.
//!
//! The run keeps the notes it wrote in [`MovedTickets`] by v1 note id, the op id of their
//! `note_add`, since an index finds no deleted note; [`moved_notes`] reads them back.

use std::collections::{BTreeMap, HashMap};

use nocentraldb::{ObjectId, Value};

use super::{author, repository, MovedTickets, ReplayError, NOTES};
use crate::opened::Opened;
use crate::write::{Write, WriteError};

/// A v1 note, as one replayed op writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteChange {
    /// The v1 note id: the op id of its `note_add`.
    pub note: String,
    /// The v1 item id of its ticket.
    pub v1_id: String,
    /// Its text; `None` for a redacted note, which is created deleted with an empty body.
    pub body: Option<String>,
    /// The op's v1 author, as v1 wrote it.
    pub author: String,
    /// The op's time, RFC 3339.
    pub at: String,
}

impl NoteChange {
    /// The redacted note `note` of the ticket `v1_id`, by `author` at `at`; set `body` to move
    /// its text.
    pub fn new(note: &str, v1_id: &str, author: &str, at: &str) -> NoteChange {
        NoteChange {
            note: note.to_owned(),
            v1_id: v1_id.to_owned(),
            body: None,
            author: author.to_owned(),
            at: at.to_owned(),
        }
    }
}

/// A moved note as the space holds it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MovedNote {
    /// The v1 item id of its ticket.
    pub ticket: String,
    pub body: String,
    pub created_at: String,
    pub created_by: String,
    pub deleted: bool,
}

/// Creates the note of `change` on its ticket, deleted when it is redacted, and returns its id.
pub(super) fn create(
    w: &mut Write<'_, '_>,
    change: &NoteChange,
    tickets: &HashMap<String, ObjectId>,
) -> Result<ObjectId, WriteError> {
    let by = author(&change.author);
    let id = w.create(
        NOTES,
        [
            ("ticket", Value::from(tickets[&change.v1_id])),
            (
                "body",
                Value::from(change.body.as_deref().unwrap_or_default()),
            ),
            ("createdAt", Value::from(change.at.as_str())),
            ("createdBy", Value::from(by.as_str())),
        ],
    )?;
    if change.body.is_none() {
        w.delete(NOTES, id)?;
    }
    Ok(id)
}

/// Every note of `moved` as the space holds it, by v1 note id.
pub async fn moved_notes(
    opened: &Opened,
    moved: &MovedTickets,
) -> Result<BTreeMap<String, MovedNote>, ReplayError> {
    let space = repository(opened)?;
    let v1: HashMap<ObjectId, &str> = moved
        .ids
        .iter()
        .map(|(v1, id)| (*id, v1.as_str()))
        .collect();
    let mut notes = BTreeMap::new();
    for (note, id) in &moved.notes {
        let Some(object) = opened.get(&space, NOTES, *id).await? else {
            continue;
        };
        let text = |name| -> Result<String, nocentraldb::Error> {
            Ok(object.get::<&str>(name)?.unwrap_or_default().to_owned())
        };
        let ticket = object
            .get::<ObjectId>("ticket")?
            .map(|t| {
                v1.get(&t)
                    .map_or_else(|| t.to_string(), |s| (*s).to_owned())
            })
            .unwrap_or_default();
        notes.insert(
            note.clone(),
            MovedNote {
                ticket,
                body: text("body")?,
                created_at: text("createdAt")?,
                created_by: text("createdBy")?,
                deleted: object.deleted(),
            },
        );
    }
    Ok(notes)
}
