//! Watching the requests of a repository (RFC 0009, "Learning of a request"): [`watch_requests`]
//! follows NoCentralDB's change event, which names the space, collection and objects each fold
//! touched, and reads the objects to keep those of the repository a caller acts for.
//!
//! **Snapshot.** The watch starts with one event of change `snapshot` per request of the
//! repository that is `open` or `accepted`, in the order of [`list_requests`], so a caller that
//! was offline misses nothing: what arrived while it was away is in the snapshot. A snapshot event
//! has origin local, since it is read from the local copy, and no thread entry.
//!
//! **Changes.** It then gives one event per change, in the order the folds come:
//!
//! - `opened`, for a request it has not seen before, incoming or outgoing;
//! - `status` and `comment`, for a thread entry of kind `status` or `comment` of such a request,
//!   with the entry; the request's own change in the same fold gives no second event;
//! - `link`, when a ticket of a held repository space starts or stops naming such a request: one
//!   event for the request it names now and one for the request it named before.
//!
//! Each event names the request as it stands after the change. A change that touches no request
//! of the repository gives no event. The watch subscribes before it reads the snapshot, so a
//! change made while it reads is not lost.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::pin::Pin;

use futures_core::Stream;
use nocentraldb::{ObjectId, Reference};

use super::read::{entry_of, list_requests, request_of, COMMENTS};
use super::side::Group;
use super::{
    Direction, Repository, Request, RequestError, RequestFilter, RequestStatus, ThreadEntry,
};
use crate::coordination_keys::REQUESTS;
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::space_kind::SpaceKind;
use crate::subscribe::Origin;
use crate::tickets::keys::TICKETS;
use crate::tickets::requested::requested;

/// What a [`RequestEvent`] reports (RFC 0009, "Public surfaces this RFC brings").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RequestChange {
    /// The request was `open` or `accepted` when the watch started.
    Snapshot,
    /// The request was created.
    Opened,
    /// The request moved to another status; the entry records it.
    Status,
    /// A comment was added to the request's thread; the entry is the comment.
    Comment,
    /// A ticket of the repository was linked to the request, or unlinked from it.
    Link,
}

impl RequestChange {
    /// The change as it is printed.
    pub fn as_str(self) -> &'static str {
        match self {
            RequestChange::Snapshot => "snapshot",
            RequestChange::Opened => "opened",
            RequestChange::Status => "status",
            RequestChange::Comment => "comment",
            RequestChange::Link => "link",
        }
    }
}

/// One event of a watch: what changed, whether this member wrote it or sync brought it, the
/// request as it stands now, and the thread entry the change wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestEvent {
    pub change: RequestChange,
    pub origin: Origin,
    pub request: Request,
    pub entry: Option<ThreadEntry>,
}

/// The stream [`watch_requests`] returns. Dropping it stops it.
pub struct RequestWatch<'a> {
    opened: &'a Opened,
    own: Repository,
    feed: Pin<Box<dyn Stream<Item = nocentraldb::Change> + Send>>,
    ready: VecDeque<RequestEvent>,
    /// The requests of the coordination space seen so far, the repository's and the others'.
    known: HashSet<ObjectId>,
    /// The request each ticket that names one of the repository's requests names, by ticket id.
    links: HashMap<ObjectId, ObjectId>,
}

impl fmt::Debug for RequestWatch<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RequestWatch")
            .field("own", &self.own)
            .field("ready", &self.ready)
            .finish_non_exhaustive()
    }
}

/// Watches the requests of the repository `own`: the snapshot first, then the changes.
pub async fn watch_requests<'a>(
    opened: &'a Opened,
    own: &Repository,
) -> Result<RequestWatch<'a>, RequestError> {
    let feed = Box::pin(opened.db().changes().subscribe());
    let snapshot = list_requests(opened, own, &RequestFilter::default()).await?;
    let every = RequestFilter {
        statuses: RequestStatus::ALL.to_vec(),
        all: true,
        ..RequestFilter::default()
    };
    let coordination = Group::of(opened).await?.id;
    let mut known = HashSet::new();
    let mut links = HashMap::new();
    for request in list_requests(opened, own, &every).await? {
        let id: ObjectId = request.id.parse().map_err(|_| RequestError::Database {
            message: format!("the request id {} is not an object id", request.id),
        })?;
        known.insert(id);
        if request.direction != Direction::Other {
            for ticket in linked(opened, coordination, id).await? {
                links.insert(ticket, id);
            }
        }
    }
    Ok(RequestWatch {
        opened,
        own: own.clone(),
        feed,
        ready: snapshot
            .into_iter()
            .map(|request| RequestEvent {
                change: RequestChange::Snapshot,
                origin: Origin::Local,
                request,
                entry: None,
            })
            .collect(),
        known,
        links,
    })
}

impl RequestWatch<'_> {
    /// The next event; `None` once the database's change event has ended.
    pub async fn next(&mut self) -> Option<Result<RequestEvent, RequestError>> {
        loop {
            if let Some(event) = self.ready.pop_front() {
                return Some(Ok(event));
            }
            let change = std::future::poll_fn(|cx| self.feed.as_mut().poll_next(cx)).await?;
            if let Err(e) = self.take(change).await {
                return Some(Err(e));
            }
        }
    }

    /// Queues the events of one collection's change in one fold.
    async fn take(&mut self, change: nocentraldb::Change) -> Result<(), RequestError> {
        let origin = match change.origin {
            nocentraldb::Origin::Local => Origin::Local,
            nocentraldb::Origin::Remote => Origin::Remote,
        };
        let space = SpaceId(change.space);
        let group = Group::of(self.opened).await?;
        if space == group.id && change.collection == REQUESTS {
            for id in change.ids {
                if self.known.insert(id) {
                    self.queue(&group, id, RequestChange::Opened, origin, None)
                        .await?;
                }
            }
        } else if space == group.id && change.collection == COMMENTS {
            for id in change.ids {
                let Some(object) = self.opened.get(&group.id, COMMENTS, id).await? else {
                    continue;
                };
                let Some(request) = object.get::<ObjectId>("request")? else {
                    continue;
                };
                self.known.insert(request);
                let entry = entry_of(&object)?;
                let kind = if entry.kind == "status" {
                    RequestChange::Status
                } else {
                    RequestChange::Comment
                };
                self.queue(&group, request, kind, origin, Some(entry))
                    .await?;
            }
        } else if change.collection == TICKETS
            && self.opened.kind(&space) == Some(SpaceKind::Repository)
        {
            for id in change.ids {
                let now = match self.opened.get(&space, TICKETS, id).await? {
                    Some(ticket) if !ticket.deleted() => ticket
                        .get::<Reference>("request")?
                        .filter(|r| SpaceId(r.space) == group.id)
                        .map(|r| r.id),
                    _ => None,
                };
                let before = match now {
                    Some(request) => self.links.insert(id, request),
                    None => self.links.remove(&id),
                };
                if now == before {
                    continue;
                }
                for request in [now, before].into_iter().flatten() {
                    self.queue(&group, request, RequestChange::Link, origin, None)
                        .await?;
                }
            }
        }
        Ok(())
    }

    /// Queues an event for the request `id`, when it is a request of the repository.
    async fn queue(
        &mut self,
        group: &Group<'_>,
        id: ObjectId,
        change: RequestChange,
        origin: Origin,
        entry: Option<ThreadEntry>,
    ) -> Result<(), RequestError> {
        let Some(object) = self.opened.get(&group.id, REQUESTS, id).await? else {
            return Ok(());
        };
        if object.deleted() {
            return Ok(());
        }
        let request = request_of(self.opened, group, &self.own, &object).await?;
        if request.direction != Direction::Other {
            self.ready.push_back(RequestEvent {
                change,
                origin,
                request,
                entry,
            });
        }
        Ok(())
    }
}

/// The tickets of the held repository spaces whose `request` names the request `id` of the
/// coordination space `coordination`.
async fn linked(
    opened: &Opened,
    coordination: SpaceId,
    id: ObjectId,
) -> Result<Vec<ObjectId>, RequestError> {
    let mut tickets = Vec::new();
    for (space, held) in opened.spaces() {
        if held.is_none() || opened.kind(space) != Some(SpaceKind::Repository) {
            continue;
        }
        for ticket in requested(opened, space, Reference::new(coordination.0, id)).await? {
            if let Ok(ticket) = ticket.id.parse() {
                tickets.push(ticket);
            }
        }
    }
    Ok(tickets)
}
