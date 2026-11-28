//! Changing a ticket (RFC 0002, "The ticket", "Commands, JSON and the seam"): `update` writes the
//! fields `--set` names and the edges and labels the relation flags add and remove, through the
//! store's one write path, as one change of the repository space, with `updatedAt` and
//! `updatedBy` beside them. Everything is checked before the write: the fields and their values
//! ([`fields`](super::fields)), the keys every edge names, and the two levels of epics and the
//! rest; a refusal writes nothing.

use nocentraldb::{ObjectId, Value};

use super::check::EPIC;
use super::create::{me, repository};
use super::fields::{settings, Field, Setting};
use super::keys::{self, TICKETS};
use super::show::read;
use super::time;
use super::{Ticket, TicketError, TicketUpdate};
use crate::id::SpaceId;
use crate::opened::Opened;

/// The index of the tickets by their parent epic.
const BY_PARENT: &str = "byParent";

/// One many-links field's change: the ids it adds and those it removes.
struct Edges {
    field: &'static str,
    add: Vec<ObjectId>,
    remove: Vec<ObjectId>,
}

/// Checks `update` and writes it to the ticket `text` names, by key or object id, in the
/// repository space of `opened`, as one change; returns the ticket as [`show`](super::show)
/// reads it.
pub async fn update(
    opened: &Opened,
    text: &str,
    update: TicketUpdate,
) -> Result<Ticket, TicketError> {
    let settings = settings(&update.set)?;
    let labels = labels(&update.add_label, &update.remove_label)?;
    let (space_id, space) = repository(opened)?;
    if opened.check_write(&space_id, TICKETS).is_err() {
        return Err(TicketError::NotATicketSpace { space: space_id });
    }
    let id = keys::resolve(opened, &space_id, text).await?;
    let pairs = [
        ("dependsOn", &update.add_dep, &update.remove_dep),
        (
            "contributesTo",
            &update.add_contributes,
            &update.remove_contributes,
        ),
        ("mentions", &update.add_mention, &update.remove_mention),
    ];
    let mut edges = Vec::new();
    for (field, add, remove) in pairs {
        edges.push(resolve_edges(opened, &space_id, id, field, add, remove).await?);
    }
    let empty = edges
        .iter()
        .all(|e| e.add.is_empty() && e.remove.is_empty());
    if settings.is_empty() && labels.0.is_empty() && labels.1.is_empty() && empty {
        return Err(TicketError::NothingToChange);
    }
    let mut values = settings_values(&settings);
    let parent = match settings.iter().find(|(f, _)| *f == Field::Parent) {
        Some((_, Setting::Parent(text))) => Some(Some((
            keys::resolve(opened, &space_id, text).await?,
            text.clone(),
        ))),
        Some(_) => Some(None),
        None => None,
    };
    levels(opened, &space_id, id, &settings, parent.as_ref()).await?;
    if let Some(Some((parent, _))) = &parent {
        values.push(("parent", Value::from(*parent)));
    }
    let me = me(space).await?.to_string();
    let now = time::now();
    values.push(("updatedAt", Value::from(now.as_str())));
    values.push(("updatedBy", Value::from(me.as_str())));
    let (add_labels, remove_labels) = labels;
    opened
        .write(&space_id, |w| {
            w.update(TICKETS, id, values)?;
            for edge in &edges {
                if !edge.add.is_empty() {
                    w.update(
                        TICKETS,
                        id,
                        [(edge.field, Value::add(edge.add.iter().copied()))],
                    )?;
                }
                if !edge.remove.is_empty() {
                    w.update(
                        TICKETS,
                        id,
                        [(edge.field, Value::remove(edge.remove.iter().copied()))],
                    )?;
                }
            }
            if !add_labels.is_empty() {
                w.update(
                    TICKETS,
                    id,
                    [("labels", Value::add(add_labels.iter().map(String::as_str)))],
                )?;
            }
            if !remove_labels.is_empty() {
                w.update(
                    TICKETS,
                    id,
                    [(
                        "labels",
                        Value::remove(remove_labels.iter().map(String::as_str)),
                    )],
                )?;
            }
            Ok(())
        })
        .await?;
    read(opened, &space_id, id).await
}

/// The stored values of every setting but the parent, which is resolved apart.
fn settings_values(settings: &[(Field, Setting)]) -> Vec<(&'static str, Value)> {
    settings
        .iter()
        .filter_map(|(field, setting)| {
            let value = match setting {
                Setting::Text(text) => Value::from(text.as_str()),
                Setting::Priority(ordinal) => Value::from(*ordinal),
                Setting::Clear => Value::clear(),
                Setting::Parent(_) => return None,
            };
            Some((field.stored(), value))
        })
        .collect()
}

/// The labels to add and to remove: none blank, none both.
fn labels(add: &[String], remove: &[String]) -> Result<(Vec<String>, Vec<String>), TicketError> {
    if let Some(text) = add.iter().chain(remove).find(|l| l.trim().is_empty()) {
        return Err(TicketError::NotALabel { text: text.clone() });
    }
    if let Some(text) = add.iter().find(|l| remove.contains(l)) {
        return Err(TicketError::AddedAndRemoved { text: text.clone() });
    }
    Ok((add.to_vec(), remove.to_vec()))
}

/// The ids the keys `add` and `remove` name for the many-links `field` of the ticket `id`: every
/// key must name a ticket of the space, none the ticket itself on an add, and none both.
async fn resolve_edges(
    opened: &Opened,
    space: &SpaceId,
    id: ObjectId,
    field: &'static str,
    add: &[String],
    remove: &[String],
) -> Result<Edges, TicketError> {
    let mut edges = Edges {
        field,
        add: Vec::new(),
        remove: Vec::new(),
    };
    for text in add {
        let target = keys::resolve(opened, space, text).await?;
        if target == id {
            return Err(TicketError::SelfEdge { key: text.clone() });
        }
        if !edges.add.contains(&target) {
            edges.add.push(target);
        }
    }
    for text in remove {
        let target = keys::resolve(opened, space, text).await?;
        if edges.add.contains(&target) {
            return Err(TicketError::AddedAndRemoved { text: text.clone() });
        }
        if !edges.remove.contains(&target) {
            edges.remove.push(target);
        }
    }
    Ok(edges)
}

/// The two levels after the update: only an epic is a parent, and an epic has none. `parent` is
/// the parent the update sets, with the text that named it, or `Some(None)` when it clears it.
async fn levels(
    opened: &Opened,
    space: &SpaceId,
    id: ObjectId,
    settings: &[(Field, Setting)],
    parent: Option<&Option<(ObjectId, String)>>,
) -> Result<(), TicketError> {
    let object = opened
        .get(space, TICKETS, id)
        .await?
        .ok_or_else(|| TicketError::Database {
            message: format!("the ticket {id} is not in the local copy"),
        })?;
    let was = object.get::<&str>("type")?.unwrap_or_default().to_owned();
    let kind = settings
        .iter()
        .find_map(|(f, s)| match (f, s) {
            (Field::Type, Setting::Text(kind)) => Some(kind.clone()),
            _ => None,
        })
        .unwrap_or_else(|| was.clone());
    let has_parent = match parent {
        Some(set) => set.is_some(),
        None => object.get::<ObjectId>("parent")?.is_some(),
    };
    if kind == EPIC && has_parent {
        return Err(TicketError::EpicWithParent);
    }
    if let Some(Some((parent, text))) = parent {
        let epic = opened
            .get(space, TICKETS, *parent)
            .await?
            .and_then(|t| t.get::<&str>("type").ok().flatten().map(|k| k == EPIC))
            .unwrap_or(false);
        if !epic || *parent == id {
            return Err(TicketError::ParentNotEpic { key: text.clone() });
        }
    }
    if was == EPIC && kind != EPIC {
        let children = opened
            .find(space, TICKETS, BY_PARENT, vec![Value::from(id)])
            .await?;
        if !children.is_empty() {
            let key = object.get::<&str>("key")?.unwrap_or_default().to_owned();
            return Err(TicketError::EpicWithChildren { key });
        }
    }
    Ok(())
}
