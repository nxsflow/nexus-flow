//! Archiving and unarchiving tickets (RFC 0002, "Statuses, closing and reopening"), with v1's
//! cascades. [`archive`] hides each closed ticket it is given together with its whole subtree,
//! only when every ticket in it is closed or archived already; [`unarchive`] shows each archived
//! ticket it is given and every archived ticket above it, never its children. As in v1, each
//! root succeeds or fails on its own and a failing root writes nothing of its subtree; a ticket
//! archived already keeps its archive time. The whole batch is one change of the repository
//! space, with `updatedAt` and `updatedBy` the writer's on every ticket it changes, and no change
//! at all when it changes none.

use std::collections::HashSet;

use nocentraldb::{Object, ObjectId, Value};

use super::create::{me, repository};
use super::keys::{self, KeyError, TICKETS};
use super::show::BY_PARENT;
use super::summary::{by_key, shown_key, text};
use super::time;
use super::TicketError;
use crate::id::SpaceId;
use crate::opened::Opened;

/// Why a root of an archive or unarchive batch was refused: v1's reasons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveReason {
    /// No ticket of the space holds the key or the object id.
    NotFound,
    /// `archive`: the ticket is not closed; close it first.
    NotClosed,
    /// `archive`: a ticket below it is neither closed nor archived; close the subtree first.
    HasOpenDescendants,
    /// `unarchive`: the ticket is not archived.
    NotArchived,
}

impl ArchiveReason {
    /// The reason's code, as v1 prints it.
    pub fn code(self) -> &'static str {
        match self {
            ArchiveReason::NotFound => "not-found",
            ArchiveReason::NotClosed => "not-closed",
            ArchiveReason::HasOpenDescendants => "has-open-descendants",
            ArchiveReason::NotArchived => "not-archived",
        }
    }
}

/// The outcome of one root of a batch: `ok`, or refused with its `reason`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootOutcome {
    /// The root as the writer named it.
    pub id: String,
    pub ok: bool,
    pub reason: Option<ArchiveReason>,
}

/// The result of an archive or unarchive batch, as v1's: one outcome per root in the order
/// given, and the keys of every ticket the batch changed, cascades included, in key order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchResult {
    pub outcomes: Vec<RootOutcome>,
    pub affected: Vec<String>,
}

/// Archives each ticket `keys` names, by key or object id, in the repository space of `opened`,
/// with its subtree, in one change.
pub async fn archive(opened: &Opened, keys: &[String]) -> Result<BatchResult, TicketError> {
    let space = space(opened)?;
    let mut batch = Batch::default();
    for key in keys {
        let Some(root) = root(opened, &space, key).await? else {
            batch.refuse(key, ArchiveReason::NotFound);
            continue;
        };
        if !batch.put_away(&root)? {
            batch.refuse(key, ArchiveReason::NotClosed);
            continue;
        }
        let below = descendants(opened, &space, root.id()).await?;
        let mut open = false;
        for ticket in &below {
            open |= !batch.put_away(ticket)?;
        }
        if open {
            batch.refuse(key, ArchiveReason::HasOpenDescendants);
            continue;
        }
        for ticket in std::iter::once(&root).chain(&below) {
            if !batch.archived(ticket)? {
                batch.change(opened, &space, ticket).await?;
            }
        }
        batch.accept(key);
    }
    let now = time::now();
    batch
        .write(
            opened,
            &space,
            ("archivedAt", Value::from(now.as_str())),
            &now,
        )
        .await
}

/// Unarchives each ticket `keys` names, by key or object id, in the repository space of
/// `opened`, with every archived ticket above it, in one change.
pub async fn unarchive(opened: &Opened, keys: &[String]) -> Result<BatchResult, TicketError> {
    let space = space(opened)?;
    let mut batch = Batch::default();
    for key in keys {
        let Some(ticket) = root(opened, &space, key).await? else {
            batch.refuse(key, ArchiveReason::NotFound);
            continue;
        };
        if !batch.archived(&ticket)? {
            batch.refuse(key, ArchiveReason::NotArchived);
            continue;
        }
        for target in
            std::iter::once(ticket.clone()).chain(ancestors(opened, &space, &ticket).await?)
        {
            if batch.archived(&target)? {
                batch.change(opened, &space, &target).await?;
            }
        }
        batch.accept(key);
    }
    let now = time::now();
    batch
        .write(opened, &space, ("archivedAt", Value::clear()), &now)
        .await
}

/// A batch as it is checked: the outcomes so far, and the tickets it changes, which later roots
/// see as changed, as v1's roots see the writes of the roots before them.
#[derive(Default)]
struct Batch {
    outcomes: Vec<RootOutcome>,
    changed: Vec<(ObjectId, String)>,
    ids: HashSet<ObjectId>,
}

impl Batch {
    fn refuse(&mut self, key: &str, reason: ArchiveReason) {
        self.outcomes.push(RootOutcome {
            id: key.to_owned(),
            ok: false,
            reason: Some(reason),
        });
    }

    fn accept(&mut self, key: &str) {
        self.outcomes.push(RootOutcome {
            id: key.to_owned(),
            ok: true,
            reason: None,
        });
    }

    /// Whether `ticket` is archived, as this batch leaves it so far.
    fn archived(&self, ticket: &Object) -> Result<bool, TicketError> {
        let stored = text(ticket, "archivedAt")?.is_some();
        Ok(stored != self.ids.contains(&ticket.id()))
    }

    /// Whether `ticket` counts as closed for an archive: closed, or archived already.
    fn put_away(&self, ticket: &Object) -> Result<bool, TicketError> {
        Ok(text(ticket, "status")?.as_deref() == Some("closed") || self.archived(ticket)?)
    }

    async fn change(
        &mut self,
        opened: &Opened,
        space: &SpaceId,
        ticket: &Object,
    ) -> Result<(), TicketError> {
        if self.ids.insert(ticket.id()) {
            let key = shown_key(opened, space, ticket).await?;
            self.changed.push((ticket.id(), key));
        }
        Ok(())
    }

    /// Writes `field` to every ticket the batch changes, at `now`, in one change, and returns
    /// the result.
    async fn write(
        self,
        opened: &Opened,
        space: &SpaceId,
        field: (&'static str, Value),
        now: &str,
    ) -> Result<BatchResult, TicketError> {
        if !self.changed.is_empty() {
            let (_, held) = repository(opened)?;
            let me = me(held).await?.to_string();
            opened
                .write(space, |w| {
                    for (id, _) in &self.changed {
                        w.update(
                            TICKETS,
                            *id,
                            [
                                field.clone(),
                                ("updatedAt", Value::from(now)),
                                ("updatedBy", Value::from(me.as_str())),
                            ],
                        )?;
                    }
                    Ok(())
                })
                .await?;
        }
        let mut affected: Vec<String> = self.changed.into_iter().map(|(_, key)| key).collect();
        affected.sort_by(|a, b| by_key(a, b));
        Ok(BatchResult {
            outcomes: self.outcomes,
            affected,
        })
    }
}

/// The repository space, which must hold tickets.
fn space(opened: &Opened) -> Result<SpaceId, TicketError> {
    let (space, _) = repository(opened)?;
    if opened.check_write(&space, TICKETS).is_err() {
        return Err(TicketError::NotATicketSpace { space });
    }
    Ok(space)
}

/// The ticket `key` names, or `None` when no ticket of the space holds it. An ambiguous key
/// refuses the whole batch, as every other command refuses it.
async fn root(opened: &Opened, space: &SpaceId, key: &str) -> Result<Option<Object>, TicketError> {
    let id = match keys::resolve(opened, space, key).await {
        Ok(id) => id,
        Err(KeyError::KeyNotFound { .. }) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    Ok(opened
        .get(space, TICKETS, id)
        .await?
        .filter(|t| !t.deleted()))
}

/// Every ticket below `root`, through `byParent`, which skips deleted tickets.
async fn descendants(
    opened: &Opened,
    space: &SpaceId,
    root: ObjectId,
) -> Result<Vec<Object>, TicketError> {
    let mut seen = HashSet::from([root]);
    let mut frontier = vec![root];
    let mut found = Vec::new();
    while let Some(parent) = frontier.pop() {
        for child in opened
            .find(space, TICKETS, BY_PARENT, vec![Value::from(parent)])
            .await?
        {
            if seen.insert(child.id()) {
                frontier.push(child.id());
                found.push(child);
            }
        }
    }
    Ok(found)
}

/// Every ticket above `ticket`, nearest first, up to the first parent that is missing or
/// deleted, or that the walk has met before.
async fn ancestors(
    opened: &Opened,
    space: &SpaceId,
    ticket: &Object,
) -> Result<Vec<Object>, TicketError> {
    let mut seen = HashSet::from([ticket.id()]);
    let mut found = Vec::new();
    let mut next = ticket.get::<ObjectId>("parent")?;
    while let Some(id) = next.filter(|id| seen.insert(*id)) {
        let Some(parent) = opened
            .get(space, TICKETS, id)
            .await?
            .filter(|t| !t.deleted())
        else {
            break;
        };
        next = parent.get::<ObjectId>("parent")?;
        found.push(parent);
    }
    Ok(found)
}
