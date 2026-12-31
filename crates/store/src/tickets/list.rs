//! Listing tickets (RFC 0002, "Commands, JSON and the seam", `list` and the lanes; "Indexes"):
//! the tickets of the repository space the lane holds ([`lanes`]), every unarchived one for
//! `list`, archived ones included when the query asks for the tickets that mention one, as v1's
//! `mention by` listed them, narrowed by the filters of a [`TicketQuery`], each as [`summary`] gives it at the
//! query's `now`, in the order the query's sort names, cut into pages ([`pages`]). `next`'s
//! tiers are computed over the whole lane before the filters narrow it, so a filter removes
//! tickets and never re-ranks the rest, as in v1. `next` alone leaves out the children of a
//! blocked epic, as v1's rule 07a does (the owner, NEX-258); the epic itself is in `blocked`.
//! Each ticket carries its `focus` and `focus_goal` ([`focus`]); `focus` keeps the tickets in
//! focus, in the order of their goals, and `goal` the tickets that serve one goal, read through
//! `byTarget` (RFC 0005, "Ranking"). A query with `details` also gives each ticket the fields a
//! board shows from `show`, its references out of the space among them, read as `show` reads them; its `dependents` come from the other
//! tickets' dependencies, so it reads every ticket however the filters narrow the list (NXS-526).
//!
//! `list` filtered by status or type reads only the unarchived tickets of that status and type,
//! through `byStatus` and `byType` with `archivedAt` unset (NXS-284). Every other read takes the
//! tickets through `byUpdatedAt`, which fixes nothing and so holds every ticket of the space, and
//! the lanes in memory: the lanes and the tickets that mention one need every ticket, and so does
//! the focus walk while a goal is in focus, since a ticket inherits its focus from tickets the
//! filters leave out. The other filters are walks over what was read, as the label filter stays
//! until NoCentralDB indexes sets (R14).

use std::collections::{BTreeSet, HashMap, HashSet};

use nocentraldb::{Object, ObjectId, Value};

use super::check::TYPES;
use super::create::{me, repository};
use super::focus;
use super::keys::{self, TICKETS};
use super::lanes::{self, Lane, Row};
use super::notes;
use super::pages::{self, Cut};
use super::reading::Reading;
use super::refs;
use super::show::{linked_keys, BY_UPDATED_AT};
use super::summary::{by_key, links, strings, summary, text};
use super::time;
use super::{Edge, NextPage, Ticket, TicketError, TicketQuery};
use crate::goals::refs as goals;
use crate::id::SpaceId;
use crate::members::{self, OWNER};
use crate::opened::Opened;

/// The status the owner's queue holds, as v1's `--status open` reads it (the owner, NEX-256).
const OPEN: &str = "open";

/// The type of a question to the owner.
const QUESTION: &str = "question";

/// The index of the tickets by status, unarchived ones with `archivedAt` unset.
const BY_STATUS: &str = "byStatus";

/// The index of the tickets by type and status, unarchived ones with `archivedAt` unset.
const BY_TYPE: &str = "byType";

/// The statuses a ticket has.
const STATUSES: [&str; 3] = ["open", "in_progress", "closed"];

/// The tickets of the repository space of `opened` that `query` asks for.
pub async fn list(opened: &Opened, query: TicketQuery) -> Result<NextPage, TicketError> {
    let lane = Lane::parse(query.lane.as_deref())?;
    let sort = lane.sort(query.sort.as_deref())?;
    check(&query)?;
    let now = match &query.now {
        Some(now) => instant("now", now)?,
        None => time::now_seconds(),
    };
    let since = query
        .since
        .as_deref()
        .map(|since| instant("since", since))
        .transpose()?;
    let (space, held) = repository(opened)?;
    let within = match &query.within {
        Some(text) => Some(keys::resolve(opened, &space, text).await?),
        None => None,
    };
    let mentioning = match &query.mentioning {
        Some(text) => Some(keys::resolve(opened, &space, text).await?),
        None => None,
    };
    let reading = Reading::of(opened);
    let members = members::list(opened).await?;
    let owners: Vec<String> = members
        .iter()
        .filter(|m| m.role.as_deref() == Some(OWNER))
        .map(|m| format!("account:{}", m.account))
        .collect();
    let order = goals::in_focus(opened).await?;
    // A ticket's focus can come from a ticket the filters leave out, so the walk over a goal in
    // focus needs them all.
    // The dependents `details` gives can be tickets the filters leave out, so it needs them all.
    let narrowed = lane == Lane::List
        && mentioning.is_none()
        && !query.details
        && (query.status.is_some() || !query.types.is_empty())
        && order.as_ref().is_none_or(Vec::is_empty);
    let objects: Vec<Object> = if narrowed {
        unarchived(opened, &space, &query).await?
    } else {
        opened
            .find(&space, TICKETS, BY_UPDATED_AT, Vec::new())
            .await?
    }
    .into_iter()
    .filter(|object| !object.deleted())
    .collect();
    reading.hold(&objects);
    let every: Vec<&Object> = objects.iter().collect();
    let mut focuses = match &order {
        Some(order) => Some(focus::walked(opened, &space, &every, &reading, order).await?),
        None => None,
    };
    if query.focus && focuses.is_none() {
        goals::held(opened)?;
    }
    let serving = match &query.goal {
        Some(text) => {
            let goal = goals::named(opened, text).await?;
            let mut serving = focus::serves(opened, &space, goal).await?;
            // A reader follows `movedTo`: what served the goal it came from serves it (RFC 0013).
            if let Some(from) = goals::came_from(opened, goal).await? {
                serving.extend(focus::serves(opened, &space, from).await?);
            }
            Some(serving)
        }
        None => None,
    };
    let mut all = Vec::new();
    for object in &objects {
        let cites = match mentioning {
            Some(cited) => links(object, "mentions")?.contains(&cited),
            None => true,
        };
        let mut read = summary(opened, &space, object, &reading, &members, now).await?;
        if query.details {
            let ticket = &mut read.ticket;
            ticket.description = text(object, "description")?.unwrap_or_default();
            ticket.design = text(object, "design")?.unwrap_or_default();
            ticket.completion_criterion = text(object, "completionCriterion")?.unwrap_or_default();
            ticket.closing_comment = text(object, "closingComment")?;
            ticket.deps = read.deps;
            ticket.contributes_to = linked_keys(opened, &space, object, "contributesTo").await?;
            ticket.notes = notes::list(opened, &space, object.id()).await?;
            ticket.references = refs::list(opened, &space, object.id()).await?;
        }
        if let Some((focus, goal)) = focuses.as_mut().and_then(|f| f.remove(&object.id())) {
            read.ticket.derived.focus = Some(focus);
            read.ticket.derived.focus_goal = goal;
        }
        let in_focus = !query.focus || read.ticket.derived.focus_goal.is_some();
        let serves = serving
            .as_ref()
            .is_none_or(|tickets| tickets.contains(&object.id()));
        let passes = cites && in_focus && serves && passes(object, &query, within, &owners)?;
        let row = Row {
            ticket: read.ticket,
            actionable: read.actionable,
        };
        all.push((row, passes));
    }
    if query.details {
        dependents(&mut all);
    }
    let blocked: HashSet<&str> = all
        .iter()
        .filter(|(row, _)| row.ticket.derived.blocked == Some(true))
        .map(|(row, _)| row.ticket.key.as_str())
        .collect();
    // The tickets that mention one are every ticket, archived ones included, as v1's
    // `mention by` listed them.
    let every = lane == Lane::List && mentioning.is_some();
    let holds = |row: &Row| {
        (every || lane.holds(row, since))
            && (lane != Lane::Next
                || row
                    .ticket
                    .parent
                    .as_deref()
                    .is_none_or(|parent| !blocked.contains(parent)))
    };
    let listed: HashSet<&str> = all
        .iter()
        .filter(|(row, passes)| *passes && holds(row))
        .map(|(row, _)| row.ticket.id.as_str())
        .collect();
    let mut items: Vec<Ticket> = if lane == Lane::Next && sort == "rank" {
        let tickets: Vec<&Ticket> = all.iter().map(|(row, _)| &row.ticket).collect();
        let candidates = all
            .iter()
            .filter(|(row, _)| holds(row))
            .map(|(row, _)| row.ticket.clone())
            .collect();
        lanes::tiered(candidates, &tickets)
    } else {
        let mut items: Vec<Ticket> = all
            .iter()
            .filter(|(row, _)| listed.contains(row.ticket.id.as_str()))
            .map(|(row, _)| row.ticket.clone())
            .collect();
        lanes::order(sort, &mut items);
        items
    };
    items.retain(|t| listed.contains(t.id.as_str()));
    if query.focus {
        items.sort_by_key(|t| t.derived.focus_goal.as_ref().map(|g| g.position));
    }
    let cache = match me(held).await {
        Ok(me) => opened.data().and_then(|d| d.derived(&me.to_string()).ok()),
        Err(_) => None,
    }
    .map(|dir| dir.join("pages"));
    let fingerprint = format!(
        "list lane={:?} status={:?} types={:?} in={:?} mentioning={:?} label={:?} assignee={:?} owner={} focus={} goal={:?} sort={sort:?} since={:?}",
        query.lane,
        query.status,
        query.types,
        within.map(|id| id.to_string()),
        mentioning.map(|id| id.to_string()),
        query.label,
        query.assignee,
        query.owner,
        query.focus,
        query.goal,
        query.since,
    );
    let cut = Cut {
        limit: query.limit,
        paginate: query.paginate,
        token: query.token.as_deref(),
    };
    Ok(pages::cut(cache, &fingerprint, items, cut))
}

/// Gives each ticket of `all` its `dependents` from the `deps` of the others, as `show` reads
/// them: each ticket whose dependencies name it, in key order.
fn dependents(all: &mut [(Row, bool)]) {
    let mut edges: HashMap<String, Vec<Edge>> = HashMap::new();
    for (row, _) in all.iter() {
        let ticket = &row.ticket;
        for dep in &ticket.deps {
            edges.entry(dep.key.clone()).or_default().push(Edge {
                key: ticket.key.clone(),
                status: ticket.status.clone(),
                done: ticket.derived.done,
                on_main: ticket.derived.on_main,
            });
        }
    }
    for (row, _) in all.iter_mut() {
        if let Some(mut dependents) = edges.remove(&row.ticket.key) {
            dependents.sort_by(|a, b| by_key(&a.key, &b.key));
            row.ticket.dependents = dependents;
        }
    }
}

/// The unarchived tickets of the open space `space` with the status and one of the types `query`
/// asks for, read through `byStatus` (`status`, `archivedAt`) or, with types, `byType` (`type`,
/// `status`, `archivedAt`) once per type and status, with `archivedAt` unset (RFC 0002,
/// "Indexes"). A ticket is read once, however often `query` names its type.
async fn unarchived(
    opened: &Opened,
    space: &SpaceId,
    query: &TicketQuery,
) -> Result<Vec<Object>, TicketError> {
    let statuses: Vec<&str> = match &query.status {
        Some(status) => vec![status.as_str()],
        None => STATUSES.to_vec(),
    };
    let mut prefixes = Vec::new();
    if query.types.is_empty() {
        for status in statuses {
            prefixes.push((BY_STATUS, vec![Value::from(status), Value::clear()]));
        }
    } else {
        let types: BTreeSet<&str> = query.types.iter().map(String::as_str).collect();
        for kind in types {
            for status in &statuses {
                let equal = vec![Value::from(kind), Value::from(*status), Value::clear()];
                prefixes.push((BY_TYPE, equal));
            }
        }
    }
    let mut objects = Vec::new();
    for (index, equal) in prefixes {
        objects.extend(opened.find(space, TICKETS, index, equal).await?);
    }
    Ok(objects)
}

/// The lane `next` (RFC 0002, "Derived state"), with the filters, order and page of `query`.
pub async fn next(opened: &Opened, query: TicketQuery) -> Result<NextPage, TicketError> {
    list(
        opened,
        TicketQuery {
            lane: Some("next".to_owned()),
            ..query
        },
    )
    .await
}

/// The time `text` as seconds after the epoch; refused, as the `field` it is, when it is no RFC
/// 3339 time.
fn instant(field: &'static str, text: &str) -> Result<i64, TicketError> {
    time::seconds(text).ok_or_else(|| TicketError::NotATime {
        field,
        text: text.to_owned(),
    })
}

/// Refuses a status or a type that is none of the model's, a token without `paginate`, and
/// `paginate` without a limit of at least 1.
fn check(query: &TicketQuery) -> Result<(), TicketError> {
    if let Some(status) = query
        .status
        .as_ref()
        .filter(|s| !STATUSES.contains(&s.as_str()))
    {
        return Err(TicketError::NotAStatus {
            text: status.clone(),
        });
    }
    if let Some(kind) = query.types.iter().find(|t| !TYPES.contains(&t.as_str())) {
        return Err(TicketError::NotAType { text: kind.clone() });
    }
    if query.token.is_some() && !query.paginate {
        return Err(TicketError::Paging {
            message: "a page token needs --paginate",
        });
    }
    if query.paginate && query.limit.unwrap_or(0) == 0 {
        return Err(TicketError::Paging {
            message: "--paginate needs a --limit of at least 1",
        });
    }
    Ok(())
}

/// Whether the stored ticket `object` passes every filter of `query`, with `within` the epic
/// `--in` names and `owners` the identities of the owner's accounts.
fn passes(
    object: &Object,
    query: &TicketQuery,
    within: Option<ObjectId>,
    owners: &[String],
) -> Result<bool, TicketError> {
    let status = text(object, "status")?.unwrap_or_default();
    let kind = text(object, "type")?.unwrap_or_default();
    let assignee = text(object, "assignee")?;
    let owners = !query.owner
        || (status == OPEN
            && (kind == QUESTION || assignee.as_ref().is_some_and(|a| owners.contains(a))));
    let label = match &query.label {
        Some(label) => strings(object, "labels")?.contains(label),
        None => true,
    };
    Ok(owners
        && label
        && query.status.as_ref().is_none_or(|s| *s == status)
        && (query.types.is_empty() || query.types.contains(&kind))
        && within.is_none_or(|epic| object.get::<ObjectId>("parent").ok().flatten() == Some(epic))
        && query
            .assignee
            .as_ref()
            .is_none_or(|a| assignee.as_ref() == Some(a)))
}
