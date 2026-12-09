//! A redaction that reaches the space as a late op (RFC 0008, "Several devices", "Redacted
//! notes"; NXS-187). The note it redacts already moved with its text, in the change of its
//! `note_add`, whose record holds the op's canonical bytes, and so the text. The catch-up's change
//! of the redaction therefore also empties the note's body and deletes it, and withholds the
//! `note_add`'s record: its outcome becomes `withheld` and its payload is cleared.
//!
//! The moved note is found among its ticket's notes by its body, time and author. Its ticket is
//! the one its `note_add`'s record links, or, for a note that waited for its ticket and whose
//! record links none, the ticket of its v1 item.

use nocentraldb::{ObjectId, Value};

use super::notes::NoteChange;
use super::{
    author, find, repository, MovedNote, MovedTickets, ReplayError, BY_TICKET, NOTES, RECORDS,
};
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::write::{Write, WriteError};

/// The records by origin.
const BY_ORIGIN: &str = "byOrigin";

/// What a late redaction withholds, as the space holds it.
#[derive(Debug, Default)]
pub(super) struct Withheld {
    records: Vec<ObjectId>,
    notes: Vec<ObjectId>,
}

impl Withheld {
    /// Finds the records of `notes`, each the `note_add` of a note that moved with its text, and
    /// the notes they moved as.
    pub(super) async fn find(
        opened: &Opened,
        space: &SpaceId,
        notes: &[NoteChange],
    ) -> Result<Withheld, ReplayError> {
        let mut withheld = Withheld::default();
        for note in notes {
            let records = opened
                .find(
                    space,
                    RECORDS,
                    BY_ORIGIN,
                    vec![Value::from(note.note.as_str())],
                )
                .await?;
            for record in records {
                withheld.records.push(record.id());
                let ticket = match record.get::<ObjectId>("ticket")? {
                    Some(ticket) => Some(ticket),
                    None => find(opened, space, &note.v1_id).await?,
                };
                let Some(ticket) = ticket else {
                    continue;
                };
                let by = author(&note.author);
                for shown in opened
                    .find(space, NOTES, BY_TICKET, vec![Value::from(ticket)])
                    .await?
                {
                    let text = |name| shown.get::<&str>(name).map(Option::unwrap_or_default);
                    if text("body")? == note.body.as_deref().unwrap_or_default()
                        && text("createdAt")? == note.at
                        && text("createdBy")? == by
                    {
                        withheld.notes.push(shown.id());
                    }
                }
            }
        }
        Ok(withheld)
    }

    /// Records the withholding in the change `w`.
    pub(super) fn write(&self, w: &mut Write<'_, '_>) -> Result<(), WriteError> {
        for note in &self.notes {
            w.update(NOTES, *note, [("body", Value::from(""))])?;
            w.delete(NOTES, *note)?;
        }
        for record in &self.records {
            w.withhold_record(*record)?;
        }
        Ok(())
    }
}

/// The object ids of the notes the ticket of `v1_id` shows, oldest first.
pub async fn note_ids(
    opened: &Opened,
    moved: &MovedTickets,
    v1_id: &str,
) -> Result<Vec<String>, ReplayError> {
    let space = repository(opened)?;
    let Some(ticket) = moved.get(v1_id) else {
        return Ok(Vec::new());
    };
    Ok(opened
        .find(&space, NOTES, BY_TICKET, vec![Value::from(ticket)])
        .await?
        .iter()
        .map(|note| note.id().to_string())
        .collect())
}

/// The note whose object id is `id`, deleted or not.
pub async fn note_by_id(opened: &Opened, id: &str) -> Result<Option<MovedNote>, ReplayError> {
    let space = repository(opened)?;
    let id: ObjectId = id.parse().map_err(|_| ReplayError::UnknownItem {
        v1_id: id.to_owned(),
    })?;
    let Some(object) = opened.get(&space, NOTES, id).await? else {
        return Ok(None);
    };
    let text = |name| -> Result<String, nocentraldb::Error> {
        Ok(object.get::<&str>(name)?.unwrap_or_default().to_owned())
    };
    Ok(Some(MovedNote {
        ticket: object
            .get::<ObjectId>("ticket")?
            .map(|t| t.to_string())
            .unwrap_or_default(),
        body: text("body")?,
        created_at: text("createdAt")?,
        created_by: text("createdBy")?,
        deleted: object.deleted(),
    }))
}
