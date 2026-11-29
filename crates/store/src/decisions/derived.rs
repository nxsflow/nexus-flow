//! A decision's derived state (RFC 0003, "Derived state"), computed on read and never stored.
//!
//! - **Superseded by** are the newer decisions of the supersessions that name it, found through
//!   `bySuperseded`, in date order.
//! - **In force** is a decision that no decision supersedes, whether the one that supersedes it is
//!   on main or not. [`superseded`] reads every supersession through `byDate` once, for a list:
//!   RFC 0001's in-memory stop-gap until a NoCentralDB view can say it (R7).
//! - **On main**, read from the checkout's local git ([`Main`]): a decision without `pr` is on
//!   main once it is made. One with `pr` is on main when a commit on the base branch has the
//!   squash or merge title of its pull request, or, where none has, once its triggering ticket is
//!   on main by RFC 0002's rule. The triggering ticket is the first label of `tickets`, followed
//!   when the decision's subject of that label links a ticket of the space; a label that links
//!   none, and `no ticket`, follow the first rule only. Without a checkout it is `None`.

use std::collections::BTreeSet;

use nocentraldb::{Object, ObjectId, Value};

use super::add::repository;
use super::{DecisionError, Linked};
use crate::derived::on_main::Main;
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::tickets;

const DECISION: &str = "decisionsDecision";
const SUBJECT: &str = "decisionsSubject";
const SUPERSESSION: &str = "decisionsSupersession";

/// What is derived for one decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Derived {
    /// The decisions that supersede it, in date order.
    pub superseded_by: Vec<Linked>,
    pub in_force: bool,
    /// `None` when it is not known, such as for a caller without a checkout.
    pub on_main: Option<bool>,
}

/// What is derived for the decision of the repository space whose object id is `id`; `None` when
/// the local copy holds no such decision.
pub async fn derived(opened: &Opened, id: &str) -> Result<Option<Derived>, DecisionError> {
    let (space, _) = repository(opened)?;
    let Ok(id) = id.parse::<ObjectId>() else {
        return Ok(None);
    };
    let Some(object) = opened.get(&space, DECISION, id).await? else {
        return Ok(None);
    };
    let superseded_by = superseded_by(opened, &space, id).await?;
    Ok(Some(Derived {
        in_force: superseded_by.is_empty(),
        superseded_by,
        on_main: on_main(opened, &space, &object, &Main::of(opened)).await?,
    }))
}

/// The object ids of every decision of the repository space that a decision supersedes, from
/// every supersession read once through `byDate`: a decision is in force when it is not among
/// them.
pub async fn superseded(opened: &Opened) -> Result<BTreeSet<String>, DecisionError> {
    let (space, _) = repository(opened)?;
    let mut ids = BTreeSet::new();
    for supersession in opened.find(&space, SUPERSESSION, "byDate", vec![]).await? {
        if let Some(older) = supersession.get::<ObjectId>("supersedes")? {
            ids.insert(older.to_string());
        }
    }
    Ok(ids)
}

/// The decisions that supersede the decision `id`, in date order.
async fn superseded_by(
    opened: &Opened,
    space: &SpaceId,
    id: ObjectId,
) -> Result<Vec<Linked>, DecisionError> {
    let mut found: Vec<(String, Linked)> = Vec::new();
    let equal = vec![Value::from(id)];
    for supersession in opened
        .find(space, SUPERSESSION, "bySuperseded", equal)
        .await?
    {
        let Some(newer) = supersession.get::<ObjectId>("decision")? else {
            continue;
        };
        let Some(object) = opened.get(space, DECISION, newer).await? else {
            continue;
        };
        if found.iter().any(|(_, l)| l.id == newer.to_string()) {
            continue;
        }
        let linked = Linked {
            id: newer.to_string(),
            handle: text(&object, "handle")?,
        };
        found.push((text(&object, "date")?, linked));
    }
    found.sort_by(|a, b| (&a.0, &a.1.handle).cmp(&(&b.0, &b.1.handle)));
    Ok(found.into_iter().map(|(_, linked)| linked).collect())
}

/// Whether the stored decision `object` is on main as `main` reads it.
pub(super) async fn on_main(
    opened: &Opened,
    space: &SpaceId,
    object: &Object,
    main: &Main,
) -> Result<Option<bool>, DecisionError> {
    if !main.known() {
        return Ok(None);
    }
    let Some(pr) = object.get::<&str>("pr")? else {
        return Ok(Some(true));
    };
    let merged = main.merged(pr);
    if merged == Some(true) {
        return Ok(merged);
    }
    let ticket = match trigger(opened, space, object).await? {
        Some(ticket) => tickets::on_main(opened, space, ticket, main)
            .await
            .map_err(|e| DecisionError::Database {
                message: e.to_string(),
            })?,
        None => Some(false),
    };
    Ok(match (merged, ticket) {
        (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    })
}

/// The ticket of the space that the decision `object`'s triggering ticket links, if any.
async fn trigger(
    opened: &Opened,
    space: &SpaceId,
    object: &Object,
) -> Result<Option<ObjectId>, DecisionError> {
    let tickets = text(object, "tickets")?;
    let Some(label) = first_label(&tickets) else {
        return Ok(None);
    };
    for subject in opened
        .find(space, SUBJECT, "byLabel", vec![Value::from(label)])
        .await?
    {
        if subject.get::<ObjectId>("decision")? == Some(object.id()) {
            if let Some(ticket) = subject.get::<ObjectId>("ticket")? {
                return Ok(Some(ticket));
            }
        }
    }
    Ok(None)
}

/// The first label of the ticket part `tickets` as written: the first of a list, the start of a
/// range, and none for `no ticket`.
fn first_label(tickets: &str) -> Option<&str> {
    let first = tickets.split(',').next()?.split(" to ").next()?.trim();
    (!first.is_empty() && first != "no ticket").then_some(first)
}

pub(super) fn text(object: &Object, field: &str) -> Result<String, DecisionError> {
    Ok(object.get::<&str>(field)?.unwrap_or_default().to_owned())
}
