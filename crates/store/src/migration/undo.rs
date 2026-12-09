//! What `nxs migrate --undo` writes into the space (RFC 0008, "Rolling back"; NXS-188).
//!
//! [`run_tickets`] finds every ticket a record of the run links, through `byRun`: the records of
//! a run carried on and the late records a catch-up adds to a complete run link the same run, so
//! a ticket only a late op wrote is found too. Each comes with the members other than the move
//! that changed it: a `updatedBy` or `createdBy`, on the ticket or on one of its notes, work links
//! or references, that is neither a v1 author (`v1:`) nor a member whose role record says
//! `migration`. The writer fields stand in until NoCentralDB says who signed a change (R6).
//! [`delete_ticket`] deletes a ticket with its notes, work links and references as one change.
//! [`run`] reads a run by its object id, as the marker names it. [`members_of`] names the
//! migration members of a run: its member, and every migration member whose role record carries
//! the same tag, as a run carried on gives its new member the tag of the one that stopped. The
//! records are not touched: they are write-once.

use std::collections::BTreeSet;

use nocentraldb::{Object, ObjectId, Value};

use super::member::ROLE;
use super::replay::{repository, ReplayError, StoredRun, BY_RUN, NOTES, RECORDS, RUNS};
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::tickets::keys::TICKETS;

/// What a ticket has besides itself, each found through its `byTicket`.
const PARTS: [&str; 3] = [NOTES, "ticketsWork", "ticketsReference"];
/// The index of a ticket's parts by their ticket.
const BY_TICKET: &str = "byTicket";
/// The role records, every one, a removed member's included, through `byTag`.
const RECORDS_OF_MEMBERS: &str = "spaceMember";
const BY_TAG: &str = "byTag";
/// The prefix of a v1 author.
const V1_AUTHOR: &str = "v1:";
/// The fields that name who wrote an object.
const WRITERS: [&str; 2] = ["createdBy", "updatedBy"];

/// A ticket a record of the run links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunTicket {
    /// Its object id.
    pub id: String,
    pub key: String,
    /// Whether it is deleted already.
    pub deleted: bool,
    /// The members other than the move that changed it, in member-id order.
    pub changed_by: Vec<String>,
}

/// The run whose object id is `id`, as the space holds it; `None` when it holds none.
pub async fn run(opened: &Opened, id: &str) -> Result<Option<StoredRun>, ReplayError> {
    let space = repository(opened)?;
    let Ok(object_id) = id.parse::<ObjectId>() else {
        return Ok(None);
    };
    let Some(object) = opened.get(&space, RUNS, object_id).await? else {
        return Ok(None);
    };
    let text = |name| -> Result<String, nocentraldb::Error> {
        Ok(object.get::<&str>(name)?.unwrap_or_default().to_owned())
    };
    Ok(Some(StoredRun {
        id: id.to_owned(),
        workspace: text("workspace")?,
        replica: text("replica")?,
        member: text("member")?,
        started_at: text("startedAt")?,
        state: text("state")?,
        ops: object.get::<i64>("ops")?.unwrap_or_default(),
        last: object.get::<i64>("last")?,
        report: object.get::<&str>("report")?.map(str::to_owned),
    }))
}

/// The migration members of the run whose member is `member`.
pub async fn members_of(opened: &Opened, member: &str) -> Result<BTreeSet<String>, ReplayError> {
    let migration = migration_members(opened).await?;
    let tag = migration
        .iter()
        .find(|(id, _)| id == member)
        .and_then(|(_, tag)| tag.clone());
    let mut members: BTreeSet<String> = migration
        .into_iter()
        .filter(|(_, t)| tag.is_some() && *t == tag)
        .map(|(id, _)| id)
        .collect();
    members.insert(member.to_owned());
    Ok(members)
}

/// Every ticket a record of the run `run` links, each once, in the order of the records.
pub async fn run_tickets(opened: &Opened, run: &str) -> Result<Vec<RunTicket>, ReplayError> {
    let space = repository(opened)?;
    let run: ObjectId = run.parse().map_err(|_| ReplayError::UnknownItem {
        v1_id: run.to_owned(),
    })?;
    let movers: BTreeSet<String> = migration_members(opened)
        .await?
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let mut seen = BTreeSet::new();
    let mut tickets = Vec::new();
    for record in opened
        .find(&space, RECORDS, BY_RUN, vec![Value::from(run)])
        .await?
    {
        let Some(id) = record.get::<ObjectId>("ticket")? else {
            continue;
        };
        if !seen.insert(id) {
            continue;
        }
        let Some(ticket) = opened.get(&space, TICKETS, id).await? else {
            continue;
        };
        let mut changed_by = BTreeSet::new();
        others(&ticket, &movers, &mut changed_by);
        for part in parts(opened, &space, id).await? {
            others(&part, &movers, &mut changed_by);
        }
        tickets.push(RunTicket {
            id: id.to_string(),
            key: ticket.get::<&str>("key")?.unwrap_or_default().to_owned(),
            deleted: ticket.deleted(),
            changed_by: changed_by.into_iter().collect(),
        });
    }
    Ok(tickets)
}

/// Deletes the ticket `id` with its notes, work links and references, as one change; what is
/// deleted already stays as it is.
pub async fn delete_ticket(opened: &Opened, id: &str) -> Result<(), ReplayError> {
    let space = repository(opened)?;
    let id: ObjectId = id.parse().map_err(|_| ReplayError::UnknownItem {
        v1_id: id.to_owned(),
    })?;
    let mut doomed = Vec::new();
    for (collection, objects) in each_part(opened, &space, id).await? {
        for object in objects.into_iter().filter(|o| !o.deleted()) {
            doomed.push((collection, object.id()));
        }
    }
    if let Some(ticket) = opened.get(&space, TICKETS, id).await? {
        if !ticket.deleted() {
            doomed.push((TICKETS, id));
        }
    }
    if doomed.is_empty() {
        return Ok(());
    }
    opened
        .write(&space, |w| {
            for (collection, object) in &doomed {
                w.delete(collection, *object)?;
            }
            Ok(())
        })
        .await?;
    Ok(())
}

/// Every migration member of the space with its tag, removed ones included.
async fn migration_members(opened: &Opened) -> Result<Vec<(String, Option<String>)>, ReplayError> {
    let space = repository(opened)?;
    let mut found = Vec::new();
    for record in opened
        .find(&space, RECORDS_OF_MEMBERS, BY_TAG, Vec::new())
        .await?
    {
        if record.get::<&str>("role")? != Some(ROLE) {
            continue;
        }
        if let Some(member) = record.get::<&str>("member")? {
            let tag = record.get::<&str>("tag")?.map(str::to_owned);
            found.push((member.to_owned(), tag));
        }
    }
    Ok(found)
}

async fn each_part(
    opened: &Opened,
    space: &SpaceId,
    ticket: ObjectId,
) -> Result<Vec<(&'static str, Vec<Object>)>, ReplayError> {
    let mut found = Vec::with_capacity(PARTS.len());
    for collection in PARTS {
        let objects = opened
            .find(space, collection, BY_TICKET, vec![Value::from(ticket)])
            .await?;
        found.push((collection, objects));
    }
    Ok(found)
}

async fn parts(
    opened: &Opened,
    space: &SpaceId,
    ticket: ObjectId,
) -> Result<Vec<Object>, ReplayError> {
    Ok(each_part(opened, space, ticket)
        .await?
        .into_iter()
        .flat_map(|(_, objects)| objects)
        .collect())
}

/// Adds to `found` each writer of `object` that is neither a v1 author nor one of `movers`.
fn others(object: &Object, movers: &BTreeSet<String>, found: &mut BTreeSet<String>) {
    for field in WRITERS {
        // Not every collection has both fields: a reference or a note is never updated.
        if let Ok(Some(writer)) = object.get::<&str>(field) {
            if !writer.is_empty() && !writer.starts_with(V1_AUTHOR) && !movers.contains(writer) {
                found.insert(writer.to_owned());
            }
        }
    }
}
