//! Notes on a ticket (RFC 0002, "Notes"): append-only text, the channel in which the owner
//! answers and pm restates. [`note`] adds one, as one change of the repository space, with
//! `createdBy` the member the database runs as and `createdAt` the instant to the microsecond;
//! [`list`] reads a ticket's notes oldest first through `byTicket`. Nothing here changes a note
//! once it is written.

use nocentraldb::{Object, ObjectId, Value};

use super::create::{me, repository};
use super::keys;
use super::time;
use super::{NewNote, Note, TicketError};
use crate::id::SpaceId;
use crate::opened::Opened;

/// The collection of the notes.
pub(super) const NOTES: &str = "ticketsNote";

/// The index of the notes by their ticket, oldest first.
const BY_TICKET: &str = "byTicket";

/// Adds `new` to the ticket it names in the repository space of `opened`, as one change; returns
/// the note as `show` lists it.
pub async fn note(opened: &Opened, new: NewNote) -> Result<Note, TicketError> {
    let (space_id, space) = repository(opened)?;
    if opened.check_write(&space_id, NOTES).is_err() {
        return Err(TicketError::NotATicketSpace { space: space_id });
    }
    let ticket = keys::resolve(opened, &space_id, &new.ticket).await?;
    let me = me(space).await?.to_string();
    let now = time::now_micros();
    let mut id = None;
    opened
        .write(&space_id, |w| {
            let values = vec![
                ("ticket", Value::from(ticket)),
                ("body", Value::from(new.body.as_str())),
                ("createdAt", Value::from(now.as_str())),
                ("createdBy", Value::from(me.as_str())),
            ];
            id = Some(w.create(NOTES, values)?);
            Ok(())
        })
        .await?;
    let id = id.expect("the note is created in the change");
    let object = opened
        .get(&space_id, NOTES, id)
        .await?
        .ok_or_else(|| TicketError::Database {
            message: format!("the note {id} is not in the local copy"),
        })?;
    shown(&object)
}

/// The notes of the ticket `ticket` of the open space `space`, oldest first.
pub(super) async fn list(
    opened: &Opened,
    space: &SpaceId,
    ticket: ObjectId,
) -> Result<Vec<Note>, TicketError> {
    opened
        .find(space, NOTES, BY_TICKET, vec![Value::from(ticket)])
        .await?
        .iter()
        .map(shown)
        .collect()
}

/// The note `object` as `show` lists it.
fn shown(object: &Object) -> Result<Note, TicketError> {
    let text = |field| -> Result<Option<String>, TicketError> {
        Ok(object.get::<&str>(field)?.map(str::to_owned))
    };
    Ok(Note {
        id: object.id().to_string(),
        body: text("body")?.unwrap_or_default(),
        reply_to: object.get::<ObjectId>("replyTo")?.map(|id| id.to_string()),
        created_at: text("createdAt")?,
        created_by: text("createdBy")?,
    })
}
