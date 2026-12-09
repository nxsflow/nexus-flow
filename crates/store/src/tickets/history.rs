//! Reading a ticket's history as `nxs ticket history` prints it (RFC 0002, "Commands, JSON and
//! the seam"; RFC 0008, "The migration records"). The v1 part of a moved ticket is read from its
//! migration records through `byTicket`, oldest first, each with the op's v1 author, time and
//! what it changed (its kind and the move's outcome). A ticket made in v2 has no v1 part. The
//! changes made in v2 are read with their signers once NoCentralDB says who signed a change
//! (R6); until then every history names R6 as what that part waits for.

use nocentraldb::Value;

use super::create::repository;
use super::keys::{self, TICKETS};
use super::summary::{shown_key, text};
use super::TicketError;
use crate::opened::Opened;

pub(crate) mod value;

/// The collection of the migration records.
const RECORDS: &str = "migrationRecord";

/// The index of the migration records by their ticket, in v1's order.
const BY_TICKET: &str = "byTicket";

/// What the v2 part of a history waits for: NoCentralDB's request to read who signed a change.
pub const WAITS_FOR: &str = "R6";

/// A ticket's history, as `nxs ticket history` prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History {
    pub key: String,
    /// The ticket's object id.
    pub id: String,
    /// The v1 item id of a moved ticket.
    pub v1_id: Option<String>,
    /// The v1 part of a moved ticket's history, oldest first; `None` for a ticket made in v2.
    pub v1: Option<Vec<V1Change>>,
    /// What the v2 part waits for.
    pub waits_for: &'static str,
}

/// One v1 op of a moved ticket's history, as its migration record holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct V1Change {
    /// The op's place in v1's order within the run that moved it.
    pub position: i64,
    /// The v1 `op_id`.
    pub origin: String,
    /// The op's domain, target kind, op type and field, joined by `/`.
    pub kind: String,
    /// The op's v1 author, as v1 wrote it.
    pub author: Option<String>,
    /// The op's v1 time, RFC 3339.
    pub wall_clock: Option<String>,
    pub lamport: i64,
    pub site: i64,
    /// What the move did with the op: `applied`, `noEffect`, `dropped`, `withheld` or
    /// `lateConflict`.
    pub outcome: String,
    /// The value the op wrote, decoded from its canonical bytes and given as v1's `--json` gives
    /// the field; `None` for an op that writes no value and for bytes that cannot be decoded.
    pub value: Option<V1Value>,
}

/// A value a v1 op wrote, typed as v1's `--json` gives the field it wrote (RFC 0002, "Commands,
/// JSON and the seam"; NXS-366).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum V1Value {
    /// The text of an item field, a note, a single custom field or a chunk: v1 kept them as text
    /// and gave them as JSON strings.
    Text(String),
    /// An entry of a list field, which v1 gave as `{"value", "label"}`, `label` only when set.
    Entry {
        value: String,
        label: Option<String>,
    },
}

/// The history of the ticket of the repository space of `opened` that `name` names, by key or
/// object id.
pub async fn history(opened: &Opened, name: &str) -> Result<History, TicketError> {
    let (space, _) = repository(opened)?;
    let id = keys::resolve(opened, &space, name).await?;
    let object = opened
        .get(&space, TICKETS, id)
        .await?
        .ok_or_else(|| TicketError::Database {
            message: format!("the ticket {id} is not in the local copy"),
        })?;
    let v1_id = text(&object, "v1Id")?;
    let v1 = match v1_id {
        Some(_) => {
            let mut changes = Vec::new();
            for record in opened
                .find(&space, RECORDS, BY_TICKET, vec![Value::from(id)])
                .await?
            {
                let text = |field| text(&record, field);
                let int = |field| -> Result<i64, TicketError> {
                    Ok(record.get::<i64>(field)?.unwrap_or_default())
                };
                changes.push(V1Change {
                    position: int("position")?,
                    origin: text("origin")?.unwrap_or_default(),
                    kind: text("kind")?.unwrap_or_default(),
                    author: text("author")?,
                    wall_clock: text("wallClock")?,
                    lamport: int("lamport")?,
                    site: int("site")?,
                    outcome: text("outcome")?.unwrap_or_default(),
                    value: value::value(text("payload")?.as_deref()),
                });
            }
            Some(changes)
        }
        None => None,
    };
    Ok(History {
        key: shown_key(opened, &space, &object).await?,
        id: id.to_string(),
        v1_id,
        v1,
        waits_for: WAITS_FOR,
    })
}
