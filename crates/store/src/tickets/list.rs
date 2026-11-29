//! Listing tickets (RFC 0002, "Commands, JSON and the seam", `list`; "Indexes"): the unarchived
//! tickets of the repository space, narrowed by the filters of a [`TicketQuery`], each as
//! [`summary`] gives it, in key order or in the `next` order ([`by_rank`]), cut into pages
//! ([`pages`]).
//!
//! The tickets are read through `byUpdatedAt`, which fixes nothing and so holds every ticket of
//! the space, and the archived ones are dropped in memory: `byStatus` and `byType` select the
//! unarchived tickets by `archivedAt` unset, which the Rust SDK at 0.1.0-beta.1 cannot ask for
//! (NEX-233). The filters are walks over what was read, as the label filter stays until
//! NoCentralDB indexes sets (R14).

use nocentraldb::{Object, ObjectId};

use super::check::TYPES;
use super::create::{me, repository};
use super::keys::{self, TICKETS};
use super::pages::{self, Cut};
use super::rank::by_rank;
use super::show::BY_UPDATED_AT;
use super::summary::{by_key, strings, summary, text};
use super::{NextPage, TicketError, TicketQuery};
use crate::derived::on_main::Main;
use crate::members::{self, OWNER};
use crate::opened::Opened;

/// The status the owner's queue holds, as v1's `--status open` reads it (the owner, NEX-256).
const OPEN: &str = "open";

/// The type of a question to the owner.
const QUESTION: &str = "question";

/// The sort by the `next` order.
const RANK: &str = "rank";

/// The sorts of `list`: key order, the default, and the `next` order.
const SORTS: [&str; 2] = ["id", RANK];

/// The statuses a ticket has.
const STATUSES: [&str; 3] = ["open", "in_progress", "closed"];

/// The tickets of the repository space of `opened` that `query` asks for.
pub async fn list(opened: &Opened, query: TicketQuery) -> Result<NextPage, TicketError> {
    check(&query)?;
    let (space, held) = repository(opened)?;
    let within = match &query.within {
        Some(text) => Some(keys::resolve(opened, &space, text).await?),
        None => None,
    };
    let main = Main::of(opened);
    let members = members::list(opened).await?;
    let owners: Vec<String> = members
        .iter()
        .filter(|m| m.role.as_deref() == Some(OWNER))
        .map(|m| format!("account:{}", m.account))
        .collect();
    let mut items = Vec::new();
    for object in opened
        .find(&space, TICKETS, BY_UPDATED_AT, Vec::new())
        .await?
    {
        if listed(&object, &query, within, &owners)? {
            items.push(summary(opened, &space, &object, &main, &members).await?.0);
        }
    }
    match query.sort.as_deref() {
        Some(RANK) => items.sort_by(by_rank),
        _ => items.sort_by(|a, b| by_key(&a.key, &b.key)),
    }
    let cache = match me(held).await {
        Ok(me) => opened.data().derived(&me.to_string()).ok(),
        Err(_) => None,
    }
    .map(|dir| dir.join("pages"));
    let fingerprint = format!(
        "list status={:?} types={:?} in={:?} label={:?} assignee={:?} owner={} sort={:?}",
        query.status,
        query.types,
        within.map(|id| id.to_string()),
        query.label,
        query.assignee,
        query.owner,
        query.sort.as_deref().unwrap_or("id"),
    );
    let cut = Cut {
        limit: query.limit,
        paginate: query.paginate,
        token: query.token.as_deref(),
    };
    Ok(pages::cut(cache, &fingerprint, items, cut))
}

/// Refuses a status, a type or a sort that is none of the model's, a token without `paginate`,
/// and `paginate` without a limit of at least 1.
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
    if let Some(sort) = query.sort.as_ref().filter(|s| !SORTS.contains(&s.as_str())) {
        return Err(TicketError::NotASort { text: sort.clone() });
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

/// Whether the stored ticket `object` is listed: neither deleted nor archived, and passing every
/// filter of `query`, with `within` the epic `--in` names and `owners` the identities of the
/// owner's accounts.
fn listed(
    object: &Object,
    query: &TicketQuery,
    within: Option<ObjectId>,
    owners: &[String],
) -> Result<bool, TicketError> {
    if object.deleted() || text(object, "archivedAt")?.is_some() {
        return Ok(false);
    }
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
