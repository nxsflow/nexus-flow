//! A ticket's lifecycle (RFC 0002, "Statuses, closing and reopening", "Who holds a ticket"):
//! [`claim`] takes an open or in-progress ticket for the member the database runs as, or for the
//! identity the writer gives, and sets it `in_progress`; [`close`] closes a ticket
//! with a reason and a resolution, `done` by default, which needs a work link, or `replaced`,
//! which needs the ticket that carries the work on. Each is one change of the repository space,
//! with `updatedAt` and `updatedBy` the writer's; everything is checked before the write, and a
//! refusal writes nothing.

use nocentraldb::{Object, ObjectId, Value};

use super::check::is_identity;
use super::create::{me, repository};
use super::keys::{self, TICKETS};
use super::show::read;
use super::time;
use super::work::WORK;
use super::{Ticket, TicketClose, TicketError};
use crate::id::SpaceId;
use crate::opened::Opened;

/// The resolutions of a closed ticket, the owner's three (NEX-56).
const RESOLUTIONS: [&str; 3] = ["done", "canceled", "replaced"];

/// The index of the work links by their ticket.
const BY_TICKET: &str = "byTicket";

/// Claims the ticket `key` names, by key or object id, in the repository space of `opened`, for
/// `assignee`, `member:<member id>` or `account:<account fingerprint>`, or for the member the
/// database runs as when `None`, in one change; returns it as [`show`](super::show) reads it.
pub async fn claim(
    opened: &Opened,
    key: &str,
    assignee: Option<String>,
) -> Result<Ticket, TicketError> {
    if let Some(text) = assignee.as_deref().filter(|a| !is_identity(a)) {
        return Err(TicketError::NotAnIdentity {
            text: text.to_owned(),
        });
    }
    let (space_id, id, ticket) = ticket(opened, key).await?;
    if status(&ticket)?.as_deref() == Some("closed") {
        return Err(TicketError::Closed {
            key: key.to_owned(),
        });
    }
    let (_, space) = repository(opened)?;
    let me = me(space).await?.to_string();
    let assignee = assignee.unwrap_or_else(|| format!("member:{me}"));
    let now = time::now();
    opened
        .write(&space_id, |w| {
            w.update(
                TICKETS,
                id,
                [
                    ("status", Value::from("in_progress")),
                    ("assignee", Value::from(assignee.as_str())),
                    ("updatedAt", Value::from(now.as_str())),
                    ("updatedBy", Value::from(me.as_str())),
                ],
            )?;
            Ok(())
        })
        .await?;
    read(opened, &space_id, id).await
}

/// Closes the ticket `key` names, by key or object id, in the repository space of `opened`, as
/// `close` asks, in one change; returns it as [`show`](super::show) reads it.
pub async fn close(opened: &Opened, key: &str, close: TicketClose) -> Result<Ticket, TicketError> {
    let reason = reason(close.reason)?;
    let resolution = close.resolution.unwrap_or_else(|| "done".to_owned());
    if !RESOLUTIONS.contains(&resolution.as_str()) {
        return Err(TicketError::NotAResolution { text: resolution });
    }
    if close.replaced_by.is_some() && resolution != "replaced" {
        return Err(TicketError::ReplacementWithoutReplaced);
    }
    let (space_id, id, ticket) = ticket(opened, key).await?;
    let shown = || key.to_owned();
    if status(&ticket)?.as_deref() == Some("closed") {
        return Err(TicketError::AlreadyClosed { key: shown() });
    }
    let replaced_by = match (resolution.as_str(), &close.replaced_by) {
        ("replaced", None) => return Err(TicketError::CloseNeedsReplacement { key: shown() }),
        (_, Some(text)) => {
            let other = keys::resolve(opened, &space_id, text).await?;
            if other == id {
                return Err(TicketError::ReplacedByItself { key: text.clone() });
            }
            Some(other)
        }
        (_, None) => None,
    };
    if resolution == "done" && !has_work(opened, &space_id, id).await? {
        return Err(TicketError::CloseNeedsWork { key: shown() });
    }
    let (_, space) = repository(opened)?;
    let me = me(space).await?.to_string();
    let now = time::now();
    let mut values = vec![
        ("status", Value::from("closed")),
        ("resolution", Value::from(resolution.as_str())),
        ("closingComment", Value::from(reason.as_str())),
        ("closedAt", Value::from(now.as_str())),
        ("updatedAt", Value::from(now.as_str())),
        ("updatedBy", Value::from(me.as_str())),
    ];
    if let Some(other) = replaced_by {
        values.push(("replacedBy", Value::from(other)));
    }
    opened
        .write(&space_id, |w| {
            w.update(TICKETS, id, values)?;
            Ok(())
        })
        .await?;
    read(opened, &space_id, id).await
}

/// A reason as given, which must not be blank.
fn reason(text: String) -> Result<String, TicketError> {
    if text.trim().is_empty() {
        return Err(TicketError::Missing { field: "reason" });
    }
    Ok(text)
}

/// The repository space, the id of the ticket `key` names in it, and the stored ticket.
async fn ticket(opened: &Opened, key: &str) -> Result<(SpaceId, ObjectId, Object), TicketError> {
    let (space_id, _) = repository(opened)?;
    if opened.check_write(&space_id, TICKETS).is_err() {
        return Err(TicketError::NotATicketSpace { space: space_id });
    }
    let id = keys::resolve(opened, &space_id, key).await?;
    let ticket =
        opened
            .get(&space_id, TICKETS, id)
            .await?
            .ok_or_else(|| TicketError::Database {
                message: format!("the ticket {id} is not in the local copy"),
            })?;
    Ok((space_id, id, ticket))
}

/// Whether the ticket `id` has at least one work link: a PR, a branch or an artifact.
async fn has_work(opened: &Opened, space: &SpaceId, id: ObjectId) -> Result<bool, TicketError> {
    Ok(!opened
        .find(space, WORK, BY_TICKET, vec![Value::from(id)])
        .await?
        .is_empty())
}

fn status(object: &Object) -> Result<Option<String>, TicketError> {
    Ok(object.get::<&str>("status")?.map(str::to_owned))
}
