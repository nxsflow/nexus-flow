//! A line's target now (RFC 0007, "Derived state"): each line is read with the current state of
//! its target, from the reader's own copy, and nothing of it is stored.
//!
//! - A ticket: its key, status, `done` and `on_main` (RFC 0002, "Derived state"). In the space the
//!   engine opened they are derived as `nxs ticket show` derives them; in another space the
//!   member holds, from the stored ticket, with `on_main` `None`, since that space's checkout is
//!   not this one.
//! - A decision: its handle and `in_force` (RFC 0003, "Derived state"), the same way.
//! - A pull request: the `state` and `on_main` of the work link with that URL, through
//!   `ticketsWork.byUrl`, or `None` when no ticket records it.
//! - A request, a goal or another repository's ticket: its resolution state, and its status
//!   where it resolves.
//!
//! A ticket or a decision of the note's space that the copy does not hold, or holds deleted,
//! reads as [`NoteTarget::Missing`] with the label written with the line.
//!
//! `open`, for a `waits` line: a ticket waits while it is not closed, a decision does not wait, a
//! pull request waits until its work link is recorded `merged` or `closed`, and a request waits
//! while it is `open`. It is `None` when the reader cannot tell: a pull request no ticket records,
//! a target the reader cannot resolve, a goal, or a line that points at nothing.

use nocentraldb::{Object, ObjectId, Reference, Space, Value};

use super::lines::ItemKind;
use super::note::{ElsewhereKind, MissingKind, NoteTarget, TargetState};
use super::StatusError;
use crate::coordination_keys::{GOALS, REQUESTS};
use crate::decisions::{self, DecisionError, DecisionKey};
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::tickets::keys::TICKETS;
use crate::tickets::{self, TicketError};

const DECISIONS: &str = "decisionsDecision";
const SUPERSESSIONS: &str = "decisionsSupersession";
const WORK: &str = "ticketsWork";

/// Where a note was read from: its space, the copy of it, and whether it is the space the engine
/// opened, whose checkout and derived state apply.
pub(super) struct Home<'a> {
    pub space: SpaceId,
    pub held: &'a Space,
    pub own: bool,
}

/// The target of the stored line `line` of a note read from `home`, now.
pub(super) async fn target(
    opened: &Opened,
    home: &Home<'_>,
    line: &Object,
) -> Result<Option<NoteTarget>, StatusError> {
    let label = line.get::<&str>("label")?.unwrap_or_default().to_owned();
    if let Some(id) = line.get::<ObjectId>("ticket")? {
        return Ok(Some(ticket(opened, home, id, label).await?));
    }
    if let Some(id) = line.get::<ObjectId>("decision")? {
        return Ok(Some(decision(opened, home, id, label).await?));
    }
    if let Some(url) = line.get::<&str>("pr")? {
        return Ok(Some(pr(opened, home, url, label).await?));
    }
    if let Some(reference) = line.get::<Reference>("elsewhere")? {
        return Ok(Some(elsewhere(opened, reference, label).await?));
    }
    Ok(None)
}

/// Whether a line of `kind` that points at `target` still waits, now.
pub(super) fn open(kind: &ItemKind, target: Option<&NoteTarget>) -> Option<bool> {
    if *kind != ItemKind::Waits {
        return None;
    }
    match target? {
        NoteTarget::Ticket { status, .. } => Some(status != "closed"),
        NoteTarget::Decision { .. } => Some(false),
        NoteTarget::Pr { state, .. } => state.as_deref().map(|s| s == "open"),
        NoteTarget::Elsewhere {
            kind,
            state: TargetState::Ok,
            status,
            ..
        } => match kind {
            Some(ElsewhereKind::Request) => status.as_deref().map(|s| s == "open"),
            Some(ElsewhereKind::RemoteTicket) => status.as_deref().map(|s| s != "closed"),
            Some(ElsewhereKind::Goal) | None => None,
        },
        NoteTarget::Elsewhere { .. } | NoteTarget::Missing { .. } => None,
    }
}

async fn ticket(
    opened: &Opened,
    home: &Home<'_>,
    id: ObjectId,
    label: String,
) -> Result<NoteTarget, StatusError> {
    let missing = |label| NoteTarget::Missing {
        kind: MissingKind::Ticket,
        id: id.to_string(),
        label,
    };
    if home.own {
        return match tickets::show(opened, &id.to_string()).await {
            Ok(t) => Ok(NoteTarget::Ticket {
                id: t.id,
                label: t.key,
                status: t.status,
                done: t.derived.done,
                on_main: t.derived.on_main,
            }),
            Err(TicketError::Database { message }) => Err(StatusError::Database { message }),
            Err(_) => Ok(missing(label)),
        };
    }
    let Some(object) = live(home.held, TICKETS, id).await? else {
        return Ok(missing(label));
    };
    let status = text(&object, "status")?.unwrap_or_default();
    let done = status == "closed" && text(&object, "resolution")?.as_deref() == Some("done");
    Ok(NoteTarget::Ticket {
        id: id.to_string(),
        label: text(&object, "key")?.unwrap_or(label),
        status,
        done: Some(done),
        on_main: None,
    })
}

async fn decision(
    opened: &Opened,
    home: &Home<'_>,
    id: ObjectId,
    label: String,
) -> Result<NoteTarget, StatusError> {
    let missing = |label| NoteTarget::Missing {
        kind: MissingKind::Decision,
        id: id.to_string(),
        label,
    };
    if home.own {
        let key = DecisionKey::from(id.to_string().as_str());
        return match decisions::show(opened, &key).await {
            Ok(d) if !d.deleted => Ok(NoteTarget::Decision {
                id: d.id,
                label: d.handle,
                in_force: d.in_force,
            }),
            Ok(_) => Ok(missing(label)),
            Err(DecisionError::Database { message }) => Err(StatusError::Database { message }),
            Err(_) => Ok(missing(label)),
        };
    }
    let Some(object) = live(home.held, DECISIONS, id).await? else {
        return Ok(missing(label));
    };
    let query = opened
        .db()
        .index(SUPERSESSIONS, "bySuperseded")?
        .equal(vec![Value::from(id)]);
    let superseded = home
        .held
        .find(query)
        .await?
        .items
        .iter()
        .any(|s| !s.deleted());
    Ok(NoteTarget::Decision {
        id: id.to_string(),
        label: text(&object, "handle")?.unwrap_or(label),
        in_force: !superseded,
    })
}

async fn pr(
    opened: &Opened,
    home: &Home<'_>,
    url: &str,
    label: String,
) -> Result<NoteTarget, StatusError> {
    let query = opened
        .db()
        .index(WORK, "byUrl")?
        .equal(vec![Value::from(url)]);
    let work = home.held.find(query).await?.items;
    let Some(link) = work.iter().find(|w| !w.deleted()) else {
        return Ok(NoteTarget::Pr {
            url: url.to_owned(),
            label,
            state: None,
            on_main: None,
        });
    };
    let mut state = text(link, "state")?;
    let mut on_main = None;
    if let (true, Some(ticket)) = (home.own, link.get::<ObjectId>("ticket")?) {
        match tickets::show(opened, &ticket.to_string()).await {
            Ok(t) => {
                if let Some(w) = t.work.iter().find(|w| w.url.as_deref() == Some(url)) {
                    state = w.state.clone();
                    on_main = w.on_main;
                }
            }
            Err(TicketError::Database { message }) => {
                return Err(StatusError::Database { message })
            }
            Err(_) => {}
        }
    }
    Ok(NoteTarget::Pr {
        url: url.to_owned(),
        label,
        state,
        on_main,
    })
}

/// A target in another space, as the reader resolves it: `not_accessible` without a copy of its
/// space, `missing` when the copy does not hold it or holds it deleted, else `ok` with its
/// status. Its kind is the collection the copy holds it in.
async fn elsewhere(
    opened: &Opened,
    reference: Reference,
    label: String,
) -> Result<NoteTarget, StatusError> {
    let space = SpaceId(reference.space);
    let unresolved = |kind, state| NoteTarget::Elsewhere {
        kind,
        space: space.to_string(),
        id: reference.id.to_string(),
        label: label.clone(),
        state,
        status: None,
        done: None,
    };
    let Some(held) = opened.copy(&space).await? else {
        return Ok(unresolved(None, TargetState::NotAccessible));
    };
    for (collection, kind) in [
        (REQUESTS, ElsewhereKind::Request),
        (GOALS, ElsewhereKind::Goal),
        (TICKETS, ElsewhereKind::RemoteTicket),
    ] {
        let Some(object) = held.get(collection, reference.id).await? else {
            continue;
        };
        if object.deleted() {
            return Ok(unresolved(Some(kind), TargetState::Missing));
        }
        let (status, done) = match kind {
            ElsewhereKind::Goal => (Some(crate::goals::refs::status(&object)?), None),
            ElsewhereKind::Request => (text(&object, "status")?, None),
            ElsewhereKind::RemoteTicket => {
                let status = text(&object, "status")?;
                let done = status.as_deref() == Some("closed")
                    && text(&object, "resolution")?.as_deref() == Some("done");
                (status, Some(done))
            }
        };
        return Ok(NoteTarget::Elsewhere {
            kind: Some(kind),
            space: space.to_string(),
            id: reference.id.to_string(),
            label,
            state: TargetState::Ok,
            status,
            done,
        });
    }
    Ok(unresolved(None, TargetState::Missing))
}

/// How the reader resolves the goal `reference` of a note's `statusGoal`.
pub(super) async fn goal_state(
    opened: &Opened,
    reference: Reference,
) -> Result<TargetState, StatusError> {
    let Some(held) = opened.copy(&SpaceId(reference.space)).await? else {
        return Ok(TargetState::NotAccessible);
    };
    Ok(match live(&held, GOALS, reference.id).await? {
        Some(_) => TargetState::Ok,
        None => TargetState::Missing,
    })
}

/// The object `id` of `collection` in `held`, unless the copy does not hold it or holds it
/// deleted.
async fn live(held: &Space, collection: &str, id: ObjectId) -> Result<Option<Object>, StatusError> {
    Ok(held
        .get(collection, id)
        .await?
        .filter(|object| !object.deleted()))
}

fn text(object: &Object, field: &str) -> Result<Option<String>, StatusError> {
    Ok(object.get::<&str>(field)?.map(str::to_owned))
}
