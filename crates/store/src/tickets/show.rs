//! Reading one ticket as `nxs ticket show` prints it (RFC 0002, "Commands, JSON and the seam"):
//! the ticket as `list` gives it ([`summary`]), with the fields `show` adds. Every field the
//! record has is filled from the stored ticket, its work links from theirs and its notes oldest
//! first; `done` and `on_main` of each dependency are derived on read (RFC 0002, "Derived
//! state"), and so are `dependents` and `mentioned_by`, by one walk over the space's tickets.
//! References out of the space are read with the state each has for the reader
//! ([`refs`](super::refs)), and `focus` from the walk over every ticket of the space
//! ([`focus`](super::focus)). The other reverse edges read empty until the tickets that write
//! them land.

use nocentraldb::{Object, ObjectId, Value};

use super::create::repository;
use super::focus;
use super::keys::{self, TICKETS};
use super::notes;
use super::reading::Reading;
use super::refs;
use super::summary::{by_key, derive, linked, links, shown_key, summary, text, Summary};
use super::time;
use super::{Edge, Ticket, TicketError};
use crate::derived::on_main::Main;
use crate::id::SpaceId;
use crate::members;
use crate::opened::Opened;

/// The ticket of the repository space of `opened` that `text` names, by key or object id.
pub async fn show(opened: &Opened, text: &str) -> Result<Ticket, TicketError> {
    let (space, _) = repository(opened)?;
    let id = keys::resolve(opened, &space, text).await?;
    read(opened, &space, id).await
}

/// The key of the ticket `ticket` names, as `show` prints it; `None` when the local copy holds
/// no such ticket in an open space.
pub async fn key_of(
    opened: &Opened,
    ticket: &members::TicketRef,
) -> Result<Option<String>, TicketError> {
    match opened.get(&ticket.space, TICKETS, ticket.object).await? {
        Some(object) => Ok(Some(shown_key(opened, &ticket.space, &object).await?)),
        None => Ok(None),
    }
}

/// The ticket `id` of the open space `space`, as `show` prints it.
pub(super) async fn read(
    opened: &Opened,
    space: &SpaceId,
    id: ObjectId,
) -> Result<Ticket, TicketError> {
    let object = opened
        .get(space, TICKETS, id)
        .await?
        .ok_or_else(|| TicketError::Database {
            message: format!("the ticket {id} is not in the local copy"),
        })?;
    let reading = Reading::of(opened);
    let members = members::list(opened).await?;
    let Summary {
        mut ticket,
        deps,
        work,
        ..
    } = summary(
        opened,
        space,
        &object,
        &reading,
        &members,
        time::now_seconds(),
    )
    .await?;
    let every: Vec<Object> = opened
        .find(space, TICKETS, BY_UPDATED_AT, Vec::new())
        .await?
        .into_iter()
        .filter(|t| !t.deleted())
        .collect();
    reading.hold(&every);
    let held: Vec<&Object> = every.iter().collect();
    if let Some(mut focuses) = focus::read(opened, space, &held, &reading).await? {
        if let Some((focus, goal)) = focuses.remove(&id) {
            ticket.derived.focus = Some(focus);
            ticket.derived.focus_goal = goal;
        }
    }
    let (dependents, mentioned_by) = reverse(opened, space, id, &reading).await?;
    let mut children = Vec::new();
    for child in opened
        .find(space, TICKETS, BY_PARENT, vec![Value::from(id)])
        .await?
    {
        children.push(shown_key(opened, space, &child).await?);
    }
    children.sort_by(|a, b| by_key(a, b));
    let replaced_by = match object.get::<ObjectId>("replacedBy")? {
        Some(other) => linked(opened, space, other).await?.map(|(key, _)| key),
        None => None,
    };
    let contributes_to = linked_keys(opened, space, &object, "contributesTo").await?;
    let mentions = linked_keys(opened, space, &object, "mentions").await?;
    let text = |field| text(&object, field);
    Ok(Ticket {
        description: text("description")?.unwrap_or_default(),
        design: text("design")?.unwrap_or_default(),
        completion_criterion: text("completionCriterion")?.unwrap_or_default(),
        closing_comment: text("closingComment")?,
        replaced_by,
        deps,
        dependents,
        children,
        contributes_to,
        mentions,
        mentioned_by,
        notes: notes::list(opened, space, id).await?,
        work,
        references: refs::list(opened, space, id).await?,
        ..ticket
    })
}

/// The tickets of `space` whose `dependsOn` names the ticket `id`, and the keys of those whose
/// `mentions` names it, each in key order. No index finds them (NoCentralDB indexes no field of
/// many links, R14), so this walks every ticket of the space; a deleted one is neither.
async fn reverse(
    opened: &Opened,
    space: &SpaceId,
    id: ObjectId,
    reading: &Reading,
) -> Result<(Vec<Edge>, Vec<String>), TicketError> {
    let mut edges = Vec::new();
    let mut mentioned_by = Vec::new();
    for ticket in opened
        .find(space, TICKETS, BY_UPDATED_AT, Vec::new())
        .await?
    {
        if ticket.deleted() {
            continue;
        }
        if links(&ticket, "mentions")?.contains(&id) {
            mentioned_by.push(reading.key(opened, space, &ticket).await?);
        }
        if !links(&ticket, "dependsOn")?.contains(&id) {
            continue;
        }
        let (done, on_main, _, _) = reading.derived(opened, space, &ticket).await?;
        edges.push(Edge {
            key: reading.key(opened, space, &ticket).await?,
            status: text(&ticket, "status")?.unwrap_or_default(),
            done: Some(done),
            on_main,
        });
    }
    edges.sort_by(|a, b| by_key(&a.key, &b.key));
    mentioned_by.sort_by(|a, b| by_key(a, b));
    Ok((edges, mentioned_by))
}

/// The index of every ticket of a space, by its last change.
pub(super) const BY_UPDATED_AT: &str = "byUpdatedAt";

/// The index of the tickets by their parent epic.
pub(super) const BY_PARENT: &str = "byParent";

/// Whether the ticket `id` of the open space `space` is on main as `main` reads it, by the rule
/// `show` derives it with; `false` when the local copy does not hold it.
pub(crate) async fn on_main(
    opened: &Opened,
    space: &SpaceId,
    id: ObjectId,
    main: &Main,
) -> Result<Option<bool>, TicketError> {
    match opened.get(space, TICKETS, id).await? {
        Some(object) => Ok(derive(opened, space, &object, main).await?.1),
        None => Ok(main.known().then_some(false)),
    }
}

/// The keys, as `nxs` shows them and in key order, of the tickets the many links `field` of
/// `object` name that the local copy holds.
pub(super) async fn linked_keys(
    opened: &Opened,
    space: &SpaceId,
    object: &Object,
    field: &str,
) -> Result<Vec<String>, TicketError> {
    let mut list = Vec::new();
    for id in links(object, field)? {
        if let Some((key, _)) = linked(opened, space, id).await? {
            list.push(key);
        }
    }
    list.sort_by(|a, b| by_key(a, b));
    Ok(list)
}
