//! References out of the space (RFC 0002, "References out of the space"): [`reference`] adds a
//! `ticketsReference` from a ticket to a ticket of another repository space, or removes it, as
//! one change of the repository space; [`list`] reads a ticket's references with the state each
//! has for the reader.
//!
//! A target is `<space id>/<object id>`, or a key, which is looked up in every other space the
//! database holds a copy of. A target that resolves is labelled by `nxs` unless the writer gives
//! a label: `<repository name> <key>` when the coordination space names the target's space,
//! `<key> <title>` otherwise. A reference resolves per reader: `ok` when the reader's copy of the
//! target's space holds the target, not deleted, `not_accessible` when the reader holds no copy
//! of that space, `missing` otherwise. Nothing derived from a reference is stored.
//!
//! A `serves` target is a goal's key or object id in the coordination space `nexus-flow.toml`
//! names (RFC 0005, "A ticket serves a goal"), labelled with the goal's key and title; a second
//! `serves` to one goal is refused, and two written concurrently are read as one. A reference of
//! the kind `serves` or `proposed` names a goal, and shows the goal's status for a reader who
//! resolves it and whether its space is the current coordination space. A ticket of the own space
//! is mentioned, not cited, and is refused.

use nocentraldb::{Object, ObjectId, Reference as Target, Space, Value};

use super::create::{me, repository};
use super::keys::{self, KeyError, BY_KEY, TICKETS};
use super::show::read;
use super::time;
use super::{GoalReference, NewReference, Reference, Ticket, TicketError};
use crate::goals::refs as goals;
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::requests::{self, CoordinationError};

/// The references.
pub(super) const REFERENCES: &str = "ticketsReference";

/// The index of the references by their ticket and kind.
const BY_TICKET: &str = "byTicket";

/// The goals, the other collection a reference's target may be in.
const GOALS: &str = "goalsGoal";

/// The kind of a reference to a goal the ticket serves.
pub(super) const SERVES: &str = "serves";

/// The kinds of reference whose target is a goal.
const GOAL_KINDS: [&str; 2] = [SERVES, "proposed"];

/// Adds `new` to the ticket of the repository space of `opened` that `key` names, by key or
/// object id, or removes the ticket's reference of its kind to its target, as one change;
/// returns the ticket as [`show`](super::show) reads it. A second `cites` of one target writes no
/// second object: a label given replaces the stored one. A second `serves` of one goal is
/// refused.
pub async fn reference(
    opened: &Opened,
    key: &str,
    new: NewReference,
) -> Result<Ticket, TicketError> {
    check(&new)?;
    let (space_id, space) = repository(opened)?;
    if opened.check_write(&space_id, REFERENCES).is_err() {
        return Err(TicketError::NotATicketSpace { space: space_id });
    }
    let id = keys::resolve(opened, &space_id, key).await?;
    let (target, goal_label) = if new.kind == SERVES {
        let (target, label) = goals::target(opened, &new.target).await?;
        (target, Some(label))
    } else {
        (target(opened, &space_id, &new.target).await?, None)
    };
    let same: Vec<Object> = stored(opened, &space_id, id, &new.kind)
        .await?
        .into_iter()
        .filter(|object| object.get::<Target>("target").ok().flatten() == Some(target))
        .collect();
    if new.remove {
        if same.is_empty() {
            return Err(TicketError::NoReference {
                key: key.to_owned(),
                target: new.target,
            });
        }
        opened
            .write(&space_id, |w| {
                for object in &same {
                    w.delete(REFERENCES, object.id())?;
                }
                Ok(())
            })
            .await?;
        return read(opened, &space_id, id).await;
    }
    if let Some(existing) = same.first() {
        if new.kind == SERVES {
            return Err(TicketError::GoalAlreadyServed {
                key: key.to_owned(),
                goal: new.target,
            });
        }
        let stored = existing.get::<&str>("label")?;
        if let Some(label) = new.label.as_deref().filter(|l| Some(*l) != stored) {
            opened
                .write(&space_id, |w| {
                    w.update(REFERENCES, existing.id(), [("label", Value::from(label))])
                })
                .await?;
        }
        return read(opened, &space_id, id).await;
    }
    let label = match new.label.or(goal_label) {
        Some(label) => Some(label),
        None => labelled(opened, target).await?,
    };
    let me = me(space).await?.to_string();
    let now = time::now_micros();
    opened
        .write(&space_id, |w| {
            let mut values = vec![
                ("ticket", Value::from(id)),
                ("kind", Value::from(new.kind.as_str())),
                ("target", Value::from(target)),
                ("createdAt", Value::from(now.as_str())),
                ("createdBy", Value::from(me.as_str())),
            ];
            if let Some(label) = &label {
                values.push(("label", Value::from(label.as_str())));
            }
            w.create(REFERENCES, values)?;
            Ok(())
        })
        .await?;
    read(opened, &space_id, id).await
}

/// The references of the ticket `id` of the open space `space`, as `show` lists them, each with
/// the state it has for this database's member: in the order they were written, then by kind,
/// space and object id. Of the references of one goal kind to one goal, the first alone is
/// listed, so two written concurrently read as one.
pub(super) async fn list(
    opened: &Opened,
    space: &SpaceId,
    id: ObjectId,
) -> Result<Vec<Reference>, TicketError> {
    let current = goals::current(opened);
    let mut references = Vec::new();
    for object in opened
        .find(space, REFERENCES, BY_TICKET, vec![Value::from(id)])
        .await?
    {
        if object.deleted() {
            continue;
        }
        let Some(target) = object.get::<Target>("target")? else {
            continue;
        };
        let resolved = state(opened, target).await?;
        let text = |field| -> Result<Option<String>, TicketError> {
            Ok(object.get::<&str>(field)?.map(str::to_owned))
        };
        let kind = text("kind")?.unwrap_or_default();
        let goal = if GOAL_KINDS.contains(&kind.as_str()) {
            let status = match &resolved {
                State::Ok(GOALS, goal) => Some(goals::status(goal)?),
                _ => None,
            };
            Some(GoalReference {
                status,
                current: current.is_some_and(|space| space.0 == target.space),
            })
        } else {
            None
        };
        let state = match resolved {
            State::Ok(..) => "ok",
            State::NotAccessible => "not_accessible",
            State::Missing => "missing",
        };
        references.push((
            text("createdAt")?,
            Reference {
                kind,
                space: target.space.to_string(),
                id: target.id.to_string(),
                label: text("label")?,
                state: state.to_owned(),
                goal,
            },
        ));
    }
    references.sort_by(|(a_at, a), (b_at, b)| {
        (a_at, &a.kind, &a.space, &a.id).cmp(&(b_at, &b.kind, &b.space, &b.id))
    });
    let mut listed: Vec<Reference> = Vec::with_capacity(references.len());
    for (_, reference) in references {
        let twin = |r: &Reference| {
            r.goal.is_some()
                && (&r.kind, &r.space, &r.id) == (&reference.kind, &reference.space, &reference.id)
        };
        if reference.goal.is_none() || !listed.iter().any(twin) {
            listed.push(reference);
        }
    }
    Ok(listed)
}

/// The checks that need no database: the kind, and a label that is one line, not blank, and
/// given only with an addition.
fn check(new: &NewReference) -> Result<(), TicketError> {
    match new.kind.as_str() {
        "cites" | SERVES => {}
        _ => {
            return Err(TicketError::NotAReferenceKind {
                text: new.kind.clone(),
            })
        }
    }
    if let Some(label) = &new.label {
        if new.remove {
            return Err(TicketError::LabelOnRemoval);
        }
        if label.trim().is_empty() || label.contains(['\n', '\r']) {
            return Err(TicketError::NotOneLine {
                field: "label",
                text: label.clone(),
            });
        }
    }
    Ok(())
}

/// The target `text` names, from the ticket's space `own`: `<space id>/<object id>`, or a key
/// that exactly one ticket of the other spaces the database holds has.
async fn target(opened: &Opened, own: &SpaceId, text: &str) -> Result<Target, TicketError> {
    let target = match ids(text) {
        Some(target) => target,
        None => by_key(opened, own, text).await?,
    };
    if target.space == own.0 {
        return Err(TicketError::CitesOwnSpace {
            target: text.to_owned(),
        });
    }
    Ok(target)
}

/// `<space id>/<object id>`, or `None` when `text` is not both.
fn ids(text: &str) -> Option<Target> {
    let (space, object) = text.split_once('/')?;
    let space: SpaceId = space.parse().ok()?;
    Some(Target::new(space.0, object.parse().ok()?))
}

/// The one ticket of the spaces the database holds, other than `own`, whose key is `key`.
async fn by_key(opened: &Opened, own: &SpaceId, key: &str) -> Result<Target, TicketError> {
    let mut holders = Vec::new();
    for (id, space) in opened.copies().await? {
        if id == *own {
            continue;
        }
        let found = opened
            .find_in(&space, TICKETS, BY_KEY, vec![Value::from(key)])
            .await?;
        holders.extend(
            found
                .iter()
                .filter(|object| !object.deleted())
                .map(|object| Target::new(id.0, object.id())),
        );
    }
    match holders.as_slice() {
        [] => Err(KeyError::KeyNotFound {
            key: key.to_owned(),
        }
        .into()),
        [one] => Ok(*one),
        _ => Err(KeyError::AmbiguousKey {
            key: key.to_owned(),
            tickets: holders
                .iter()
                .map(|t| format!("{}/{}", t.space, t.id))
                .collect(),
        }
        .into()),
    }
}

/// What the database holds of a reference's target.
enum State {
    /// The target, not deleted, in the collection a reference may name that holds it.
    Ok(&'static str, Box<Object>),
    /// No copy of the target's space.
    NotAccessible,
    /// A copy of the space, without the target.
    Missing,
}

async fn state(opened: &Opened, target: Target) -> Result<State, TicketError> {
    let Some(space) = opened.copy(&SpaceId(target.space)).await? else {
        return Ok(State::NotAccessible);
    };
    for collection in [TICKETS, GOALS] {
        if let Some(object) = held(&space, collection, target.id).await? {
            return Ok(State::Ok(collection, Box::new(object)));
        }
    }
    Ok(State::Missing)
}

async fn held(
    space: &Space,
    collection: &str,
    id: ObjectId,
) -> Result<Option<Object>, TicketError> {
    Ok(space
        .get(collection, id)
        .await?
        .filter(|object| !object.deleted()))
}

/// The label `nxs` writes for `target` when the database holds it: `<repository name> <key>`
/// when a repository record of the coordination space names its space, `<key> <title>`
/// otherwise; `None` when the target does not resolve.
async fn labelled(opened: &Opened, target: Target) -> Result<Option<String>, TicketError> {
    let State::Ok(_, object) = state(opened, target).await? else {
        return Ok(None);
    };
    let key = object.get::<&str>("key")?.unwrap_or_default().to_owned();
    let space = target.space.to_string();
    let named = match requests::list(opened).await {
        Ok(repositories) => repositories.into_iter().find(|r| r.space == space),
        Err(CoordinationError::NotJoined | CoordinationError::SeveralHeld { .. }) => None,
        Err(e) => {
            return Err(TicketError::Database {
                message: e.to_string(),
            })
        }
    };
    Ok(Some(match named {
        Some(repository) => format!("{} {key}", repository.name),
        None => {
            let title = object.get::<&str>("title")?.unwrap_or_default();
            format!("{key} {title}")
        }
    }))
}

/// The references of the ticket `id` of the kind `kind`, deleted ones left out.
pub(super) async fn stored(
    opened: &Opened,
    space: &SpaceId,
    id: ObjectId,
    kind: &str,
) -> Result<Vec<Object>, TicketError> {
    Ok(opened
        .find(space, REFERENCES, BY_TICKET, vec![Value::from(id)])
        .await?
        .into_iter()
        .filter(|object| {
            !object.deleted() && object.get::<&str>("kind").ok().flatten() == Some(kind)
        })
        .collect())
}
