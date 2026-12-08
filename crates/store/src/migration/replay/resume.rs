//! What a run that stopped left in the space (RFC 0008, "A second run, and a run that stopped"):
//! the position of the last op it wrote and the tickets it wrote, which the next run carries on
//! from. Every change of a run is complete, and the change of an op also sets the run's `last`,
//! so the two never disagree. A ticket is found through the record of the op that created it,
//! which links it: an index finds no deleted ticket, a record links one all the same.

use std::collections::BTreeMap;

use nocentraldb::{ObjectId, Value};

use super::{repository, MovedTickets, ReplayError, BY_RUN, NOTES, RECORDS, RUNS};
use crate::opened::Opened;

/// A ticket's notes, oldest first.
const BY_TICKET: &str = "byTicket";

/// What a run wrote before it stopped.
#[derive(Debug, Default)]
pub struct Resumed {
    /// The run's `last`: the position of the last op it wrote, `None` before the first.
    pub last: Option<i64>,
    /// The tickets it wrote, by v1 id, deleted ones included.
    pub tickets: MovedTickets,
}

/// A note as the space shows it on its ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownNote {
    pub body: String,
    pub created_at: String,
    pub created_by: String,
}

/// What the run `run` wrote, as the space of `opened` holds it.
pub async fn resume(opened: &Opened, run: &str) -> Result<Resumed, ReplayError> {
    let space = repository(opened)?;
    let id: ObjectId = run.parse().map_err(|_| ReplayError::UnknownItem {
        v1_id: run.to_owned(),
    })?;
    let last = match opened.get(&space, RUNS, id).await? {
        Some(object) => object.get::<i64>("last")?,
        None => None,
    };
    let mut tickets = MovedTickets::default();
    for record in opened
        .find(&space, RECORDS, BY_RUN, vec![Value::from(id)])
        .await?
    {
        if let (Some(item), Some(ticket)) = (
            record.get::<&str>("item")?,
            record.get::<ObjectId>("ticket")?,
        ) {
            tickets.ids.entry(item.to_owned()).or_insert(ticket);
        }
    }
    Ok(Resumed { last, tickets })
}

/// The notes each ticket of `moved` shows, by v1 id, oldest first; a deleted note is shown by
/// none.
pub async fn notes_by_ticket(
    opened: &Opened,
    moved: &MovedTickets,
) -> Result<BTreeMap<String, Vec<ShownNote>>, ReplayError> {
    let space = repository(opened)?;
    let mut shown = BTreeMap::new();
    for (v1_id, id) in &moved.ids {
        let mut notes = Vec::new();
        for note in opened
            .find(&space, NOTES, BY_TICKET, vec![Value::from(*id)])
            .await?
        {
            let text = |name| -> Result<String, nocentraldb::Error> {
                Ok(note.get::<&str>(name)?.unwrap_or_default().to_owned())
            };
            notes.push(ShownNote {
                body: text("body")?,
                created_at: text("createdAt")?,
                created_by: text("createdBy")?,
            });
        }
        shown.insert(v1_id.clone(), notes);
    }
    Ok(shown)
}
