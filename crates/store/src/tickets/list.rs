//! Listing tickets (RFC 0002, "Commands, JSON and the seam", `list`; "Indexes"): the unarchived
//! tickets of the repository space, narrowed by the filters of a [`TicketQuery`], each as
//! [`summary`] gives it, in key order.
//!
//! The tickets are read through `byUpdatedAt`, which fixes nothing and so holds every ticket of
//! the space, and the archived ones are dropped in memory: `byStatus` and `byType` select the
//! unarchived tickets by `archivedAt` unset, which the Rust SDK at 0.1.0-beta.1 cannot ask for
//! (NEX-233). The filters are walks over what was read, as the label filter stays until
//! NoCentralDB indexes sets (R14).

use nocentraldb::{Object, ObjectId};

use super::check::TYPES;
use super::create::repository;
use super::keys::{self, TICKETS};
use super::show::BY_UPDATED_AT;
use super::summary::{by_key, summary, text};
use super::{TicketError, TicketPage, TicketQuery};
use crate::derived::on_main::Main;
use crate::members;
use crate::opened::Opened;

/// The statuses a ticket has.
const STATUSES: [&str; 3] = ["open", "in_progress", "closed"];

/// The tickets of the repository space of `opened` that `query` asks for.
pub async fn list(opened: &Opened, query: TicketQuery) -> Result<TicketPage, TicketError> {
    check(&query)?;
    let (space, _) = repository(opened)?;
    let within = match &query.within {
        Some(text) => Some(keys::resolve(opened, &space, text).await?),
        None => None,
    };
    let main = Main::of(opened);
    let members = members::list(opened).await?;
    let mut items = Vec::new();
    for object in opened
        .find(&space, TICKETS, BY_UPDATED_AT, Vec::new())
        .await?
    {
        if listed(&object, &query, within)? {
            items.push(summary(opened, &space, &object, &main, &members).await?.0);
        }
    }
    items.sort_by(|a, b| by_key(&a.key, &b.key));
    Ok(TicketPage {
        total: items.len(),
        items,
        ..TicketPage::default()
    })
}

/// Refuses a status or a type that is none of the model's.
fn check(query: &TicketQuery) -> Result<(), TicketError> {
    if let Some(status) = query.status.as_ref().filter(|s| !STATUSES.contains(&s.as_str())) {
        return Err(TicketError::NotAStatus {
            text: status.clone(),
        });
    }
    if let Some(kind) = query.types.iter().find(|t| !TYPES.contains(&t.as_str())) {
        return Err(TicketError::NotAType { text: kind.clone() });
    }
    Ok(())
}

/// Whether the stored ticket `object` is listed: neither deleted nor archived, and passing every
/// filter of `query`, with `within` the epic `--in` names.
fn listed(
    object: &Object,
    query: &TicketQuery,
    within: Option<ObjectId>,
) -> Result<bool, TicketError> {
    if object.deleted() || text(object, "archivedAt")?.is_some() {
        return Ok(false);
    }
    let status = text(object, "status")?.unwrap_or_default();
    let kind = text(object, "type")?.unwrap_or_default();
    let assignee = text(object, "assignee")?;
    Ok(query.status.as_ref().is_none_or(|s| *s == status)
        && (query.types.is_empty() || query.types.contains(&kind))
        && within.is_none_or(|epic| object.get::<ObjectId>("parent").ok().flatten() == Some(epic))
        && query
            .assignee
            .as_ref()
            .is_none_or(|a| assignee.as_ref() == Some(a)))
}
