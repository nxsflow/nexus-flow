//! A ticket's `request` reference (RFC 0009, "From a request to tickets"): [`of`] reads it as a
//! ticket's JSON shows it, and [`set`] and [`clear`] write it, for `nxs request link` and
//! `unlink`.
//!
//! **Reading.** The reference resolves against every copy the database holds. A reader that
//! holds the request reads its key and status, and the relation: `serves` when the request's
//! `to` record names the ticket's own space, `waits` otherwise. A reader that does not hold it,
//! such as a role session, which is not a member of the coordination space, reads the request
//! from a copy of it in an ad-hoc space it holds, the copy whose `source` names the request; with
//! no copy, it reads only the request's id, with `null` key, relation and status: the ticket
//! stores nothing else of it.
//!
//! **Writing.** [`set`] writes the reference, with `updatedAt` and `updatedBy`, and, when a goal
//! is given and the ticket serves no goal, a `serves` reference to it, in one change of the
//! repository space. [`clear`] clears the reference.

use nocentraldb::{Object, ObjectId, Reference as Target, Value};

use super::create::{me, repository};
use super::keys::{self, TICKETS};
use super::refs::{stored, REFERENCES, SERVES};
use super::show::read;
use super::summary::text;
use super::time;
use super::{Ticket, TicketError, TicketRequest};
use crate::coordination_keys::REQUESTS;
use crate::derived::request_block;
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::requests::repositories::COLLECTION as REPOSITORIES;

/// The request the stored ticket `object` of the space `space` names, as its JSON shows it: read
/// from the request when the database holds it, and otherwise from a copy of it in an ad-hoc
/// space the database holds.
pub(super) async fn of(
    opened: &Opened,
    space: &SpaceId,
    object: &Object,
) -> Result<Option<TicketRequest>, TicketError> {
    let Some(target) = object.get::<Target>("request")? else {
        return Ok(None);
    };
    let mut named = TicketRequest {
        id: target.id.to_string(),
        key: None,
        relation: None,
        status: None,
    };
    let held = match opened.copy(&SpaceId(target.space)).await? {
        Some(copy) => copy
            .get(REQUESTS, target.id)
            .await?
            .filter(|r| !r.deleted())
            .map(|request| (copy, request)),
        None => None,
    };
    let found = match held {
        Some(found) => Some(found),
        None => request_block::copy(opened, target).await?,
    };
    let Some((holder, request)) = found else {
        return Ok(Some(named));
    };
    named.key = text(&request, "key")?;
    named.status = text(&request, "status")?;
    if let Some(to) = request.get::<ObjectId>("to")? {
        if let Some(record) = holder.get(REPOSITORIES, to).await? {
            let serves = text(&record, "space")?.as_deref() == Some(space.to_string().as_str());
            named.relation = Some(if serves { "serves" } else { "waits" }.to_owned());
        }
    }
    Ok(Some(named))
}

/// Points the ticket `ticket`, by key or object id, of the repository space at `request`, and,
/// when `goal` gives a goal and its label and the ticket serves no goal, makes it serve that
/// goal, in one change; returns the ticket as `show` reads it.
pub(crate) async fn set(
    opened: &Opened,
    ticket: &str,
    request: Target,
    goal: Option<(Target, String)>,
) -> Result<Ticket, TicketError> {
    let (space_id, space) = repository(opened)?;
    let id = keys::resolve(opened, &space_id, ticket).await?;
    let object =
        opened
            .get(&space_id, TICKETS, id)
            .await?
            .ok_or_else(|| TicketError::Database {
                message: format!("the ticket {id} is not in the local copy"),
            })?;
    let same = object.get::<Target>("request")? == Some(request);
    let goal = match goal {
        Some(goal) if stored(opened, &space_id, id, SERVES).await?.is_empty() => Some(goal),
        _ => None,
    };
    if same && goal.is_none() {
        return read(opened, &space_id, id).await;
    }
    let me = me(space).await?.to_string();
    let now = time::now_micros();
    let updated = time::now();
    opened
        .write(&space_id, |w| {
            if !same {
                w.update(
                    TICKETS,
                    id,
                    [
                        ("request", Value::from(request)),
                        ("updatedAt", Value::from(updated.as_str())),
                        ("updatedBy", Value::from(me.as_str())),
                    ],
                )?;
            }
            if let Some((target, label)) = &goal {
                w.create(
                    REFERENCES,
                    [
                        ("ticket", Value::from(id)),
                        ("kind", Value::from(SERVES)),
                        ("target", Value::from(*target)),
                        ("label", Value::from(label.as_str())),
                        ("createdAt", Value::from(now.as_str())),
                        ("createdBy", Value::from(me.as_str())),
                    ],
                )?;
            }
            Ok(())
        })
        .await?;
    read(opened, &space_id, id).await
}

/// Clears the `request` reference of the ticket `ticket`, by key or object id, of the repository
/// space; returns the ticket as `show` reads it, or `None`, writing nothing, when it names no
/// request.
pub(crate) async fn clear(opened: &Opened, ticket: &str) -> Result<Option<Ticket>, TicketError> {
    let (space_id, space) = repository(opened)?;
    let id = keys::resolve(opened, &space_id, ticket).await?;
    let named = opened
        .get(&space_id, TICKETS, id)
        .await?
        .map(|object| object.get::<Target>("request"))
        .transpose()?
        .flatten();
    if named.is_none() {
        return Ok(None);
    }
    let me = me(space).await?.to_string();
    let updated = time::now();
    opened
        .write(&space_id, |w| {
            w.update(
                TICKETS,
                id,
                [
                    ("request", Value::clear()),
                    ("updatedAt", Value::from(updated.as_str())),
                    ("updatedBy", Value::from(me.as_str())),
                ],
            )
        })
        .await?;
    read(opened, &space_id, id).await.map(Some)
}
