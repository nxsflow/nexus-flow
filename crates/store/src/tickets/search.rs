//! Searching tickets (RFC 0002, "Commands, JSON and the seam", `search`; "Indexes"): the
//! tickets of the repository space one of whose title, description, design, acceptance criteria
//! or notes holds a text, ignoring case, as v1's `nxf search` matched them. A deleted or archived
//! ticket is not found. Each match is the ticket as `list` gives it ([`summary`]), and the
//! matches come grouped as v1's search grouped them, by lane: the ready and claimed tickets in
//! the `next` order, then the blocked ones in the same order, then the deferred ones, the soonest
//! defer date first, then the open ones whose readiness is not known in the `next` order, then
//! the closed ones, the newest close first. A ticket under a blocked epic counts as blocked, as
//! v1's search counted it, since `next` leaves it out (the owner, NEX-258).
//!
//! The texts are matched through the full-text cache under `derived/<member id>/`
//! ([`crate::derived::search`]), RFC 0002's stop-gap until NoCentralDB offers full-text search
//! (R15). NoCentralDB offers no database version, so the cache is keyed by a digest of the texts
//! it holds, read through `byUpdatedAt` and each ticket's `byTicket` notes: a search reads them
//! all, rebuilds the cache when the digest moved, and deleting the cache changes no answer.

use nocentraldb::{ObjectId, Value};

use super::create::{me, repository};
use super::keys::TICKETS;
use super::lanes;
use super::notes::{BY_TICKET, NOTES};
use super::reading::Reading;
use super::show::BY_UPDATED_AT;
use super::summary::{summary, text};
use super::time;
use super::{Ticket, TicketError};
use crate::derived::search::{self, Cache, Entry};
use crate::members;
use crate::opened::Opened;

/// The fields of a ticket a search reads, besides its notes.
const FIELDS: [&str; 4] = ["title", "description", "design", "completionCriterion"];

/// The tickets of the repository space of `opened` that `wanted` finds, grouped by lane.
pub async fn search(opened: &Opened, wanted: &str) -> Result<Vec<Ticket>, TicketError> {
    let (space, held) = repository(opened)?;
    let mut objects = Vec::new();
    for object in opened
        .find(&space, TICKETS, BY_UPDATED_AT, Vec::new())
        .await?
    {
        if !object.deleted() {
            objects.push(object);
        }
    }
    objects.sort_by_key(|o| o.id().to_string());
    let mut entries = Vec::with_capacity(objects.len());
    for object in &objects {
        let mut texts = Vec::new();
        for field in FIELDS {
            texts.extend(text(object, field)?);
        }
        let mut notes = Vec::new();
        for note in opened
            .find(&space, NOTES, BY_TICKET, vec![Value::from(object.id())])
            .await?
        {
            if !note.deleted() {
                notes.push((
                    note.id().to_string(),
                    text(&note, "body")?.unwrap_or_default(),
                ));
            }
        }
        notes.sort();
        texts.extend(notes.into_iter().map(|(_, body)| body));
        entries.push(Entry {
            id: object.id().to_string(),
            texts,
        });
    }
    let version = search::version(&entries);
    let dir = match me(held).await {
        Ok(me) => opened.data().and_then(|d| d.derived(&me.to_string()).ok()),
        Err(_) => None,
    };
    let cache = match dir.as_deref().and_then(|d| Cache::load(d, &version)) {
        Some(cache) => cache,
        None => {
            let cache = Cache::build(version, &entries);
            if let Some(dir) = &dir {
                cache.keep(dir);
            }
            cache
        }
    };
    let matching = cache.matching(wanted);
    let reading = Reading::of(opened);
    reading.hold(&objects);
    let members = members::list(opened).await?;
    let now = time::now_seconds();
    let mut groups: [Vec<Ticket>; 5] = Default::default();
    for object in objects
        .iter()
        .filter(|o| matching.contains(&o.id().to_string().as_str()))
    {
        let read = summary(opened, &space, object, &reading, &members, now).await?;
        let ticket = read.ticket;
        if ticket.archived_at.is_some() {
            continue;
        }
        let under_blocked = match object.get::<ObjectId>("parent")? {
            Some(parent) => match objects.iter().find(|o| o.id() == parent) {
                Some(epic) => {
                    summary(opened, &space, epic, &reading, &members, now)
                        .await?
                        .ticket
                        .derived
                        .blocked
                        == Some(true)
                }
                None => false,
            },
            None => false,
        };
        let derived = &ticket.derived;
        let group = match ticket.status.as_str() {
            "closed" => 4,
            _ if under_blocked || derived.blocked == Some(true) => 1,
            "in_progress" => 0,
            _ if derived.ready == Some(true) => 0,
            _ if derived.deferred == Some(true) => 2,
            _ => 3,
        };
        groups[group].push(ticket);
    }
    let sorts = ["rank", "rank", "defer", "rank", "closed"];
    let mut found = Vec::new();
    for (group, sort) in groups.iter_mut().zip(sorts) {
        lanes::order(sort, group);
        found.append(group);
    }
    Ok(found)
}
