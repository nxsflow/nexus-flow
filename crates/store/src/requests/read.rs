//! Reading requests as the local copy holds them (RFC 0009, "Learning of a request", "Goals and
//! ranking"): [`list_requests`] reads through `byTo` and `byFrom`, and orders the requests that
//! serve a goal in focus first, then by `openedAt`, oldest first, then by key; [`show_request`]
//! reads one request with its body, its thread through `byRequest` in order, and the repository's
//! own tickets whose `request` names it.

use std::cmp::Ordering;

use nocentraldb::{Object, ObjectId, Reference, Value};

use super::side::Group;
use super::{
    Direction, Repository, Request, RequestDetail, RequestError, RequestFilter, RequestGoal,
    RequestStatus, RequestTicket, ThreadEntry,
};
use crate::coordination_keys::{self, GOALS, REQUESTS};
use crate::opened::Opened;
use crate::space_kind::SpaceKind;
use crate::tickets::keys::{Key, KeyError};
use crate::tickets::requested::requested;

/// The collection of the thread entries.
pub(super) const COMMENTS: &str = "requestsComment";

/// The index of a request's thread, in order.
const BY_REQUEST: &str = "byRequest";

/// The index of the requests by the repository asked and status, oldest first.
const BY_TO: &str = "byTo";

/// The index of the requests by the repository that asks and status, oldest first.
const BY_FROM: &str = "byFrom";

/// The index of the requests by the goal they serve and status.
const BY_GOAL: &str = "byGoal";

/// The requests `filter` names, as the repository `own` sees them, in the order of
/// [`list_requests`]'s module.
pub async fn list_requests(
    opened: &Opened,
    own: &Repository,
    filter: &RequestFilter,
) -> Result<Vec<Request>, RequestError> {
    let group = Group::of(opened).await?;
    let statuses = if filter.statuses.is_empty() {
        vec![RequestStatus::Open, RequestStatus::Accepted]
    } else {
        filter.statuses.clone()
    };
    let mine = group.own(own);
    let mut queries: Vec<(&str, ObjectId)> = Vec::new();
    if filter.all {
        queries.extend(group.records.iter().map(|r| (BY_TO, r.id)));
    } else {
        if matches!(filter.direction, None | Some(Direction::Incoming)) {
            queries.extend(mine.iter().map(|id| (BY_TO, *id)));
        }
        if matches!(filter.direction, None | Some(Direction::Outgoing)) {
            queries.extend(mine.iter().map(|id| (BY_FROM, *id)));
        }
    }
    let mut objects: Vec<Object> = Vec::new();
    for (index, record) in queries {
        for status in &statuses {
            let equal = vec![Value::from(record), Value::from(status.as_str())];
            for object in opened.find(&group.id, REQUESTS, index, equal).await? {
                if !object.deleted() && !objects.iter().any(|o| o.id() == object.id()) {
                    objects.push(object);
                }
            }
        }
    }
    let mut requests = Vec::new();
    for object in &objects {
        let request = request_of(opened, &group, own, object).await?;
        if filter.direction.is_none_or(|d| d == request.direction) {
            requests.push(request);
        }
    }
    requests.sort_by(order);
    Ok(requests)
}

/// The requests of every status that serve the goal `goal` of the coordination space, read
/// through `byGoal`, in the order of [`list_requests`], as the checkout's repository sees them:
/// the one [`own_repository`] gives, or none for a database whose repository is not in the group,
/// so that every request reads as `other`.
///
/// [`own_repository`]: super::own_repository
pub(crate) async fn serving_goal(
    opened: &Opened,
    goal: ObjectId,
) -> Result<Vec<Request>, RequestError> {
    let own = match super::own_repository(opened).await {
        Ok(own) => own,
        Err(RequestError::NotInGroup { .. })
        | Err(RequestError::Repository(super::CoordinationError::NoCheckout)) => Repository {
            name: String::new(),
            space: String::new(),
            left: false,
            ticket_link: None,
        },
        Err(e) => return Err(e),
    };
    let group = Group::of(opened).await?;
    let mut requests = Vec::new();
    for status in RequestStatus::ALL {
        let equal = vec![Value::from(goal), Value::from(status.as_str())];
        for object in opened.find(&group.id, REQUESTS, BY_GOAL, equal).await? {
            if !object.deleted()
                && !requests
                    .iter()
                    .any(|r: &Request| r.id == object.id().to_string())
            {
                requests.push(request_of(opened, &group, &own, &object).await?);
            }
        }
    }
    requests.sort_by(order);
    Ok(requests)
}

/// Goal in focus first, then `openedAt`, oldest first, then key, then object id.
fn order(a: &Request, b: &Request) -> Ordering {
    let focus = |r: &Request| !r.goal.as_ref().is_some_and(|g| g.in_focus);
    focus(a)
        .cmp(&focus(b))
        .then_with(|| a.opened_at.cmp(&b.opened_at))
        .then_with(|| match (a.key.parse::<Key>(), b.key.parse::<Key>()) {
            (Ok(x), Ok(y)) => x.cmp(&y),
            _ => a.key.cmp(&b.key),
        })
        .then_with(|| a.id.cmp(&b.id))
}

/// The request `text` names, by key or object id, as the repository `own` sees it, with its
/// body, thread and the repository's tickets for it.
pub async fn show_request(
    opened: &Opened,
    own: &Repository,
    text: &str,
) -> Result<RequestDetail, RequestError> {
    let group = Group::of(opened).await?;
    let id = resolve(opened, &group, text).await?;
    detail(opened, &group, own, id).await
}

/// The object id of the request `text` names in the coordination space of `group`.
pub(super) async fn resolve(
    opened: &Opened,
    group: &Group<'_>,
    text: &str,
) -> Result<ObjectId, RequestError> {
    let not_found = || RequestError::RequestNotFound {
        request: text.to_owned(),
    };
    match coordination_keys::resolve(opened, &group.id, text).await {
        Ok(keyed) if keyed.collection == REQUESTS => Ok(keyed.id),
        Ok(_) | Err(KeyError::KeyNotFound { .. }) => Err(not_found()),
        Err(e) => Err(e.into()),
    }
}

/// The request `id` of the coordination space of `group`, as `show` gives it.
pub(super) async fn detail(
    opened: &Opened,
    group: &Group<'_>,
    own: &Repository,
    id: ObjectId,
) -> Result<RequestDetail, RequestError> {
    let object = opened.get(&group.id, REQUESTS, id).await?.ok_or_else(|| {
        RequestError::RequestNotFound {
            request: id.to_string(),
        }
    })?;
    let request = request_of(opened, group, own, &object).await?;
    let thread = thread(opened, group, id).await?;
    let tickets = tickets(opened, group, own, &request, id).await?;
    Ok(RequestDetail {
        body: text(&object, "body")?.unwrap_or_default(),
        request,
        thread,
        tickets,
    })
}

/// The request `object` as the repository `own` sees it.
pub(super) async fn request_of(
    opened: &Opened,
    group: &Group<'_>,
    own: &Repository,
    object: &Object,
) -> Result<Request, RequestError> {
    let from = group.repository(object.get::<ObjectId>("from")?);
    let to = group.repository(object.get::<ObjectId>("to")?);
    let direction = if to.space == own.space {
        Direction::Incoming
    } else if from.space == own.space {
        Direction::Outgoing
    } else {
        Direction::Other
    };
    let goal = match object.get::<ObjectId>("goal")? {
        Some(goal) => opened
            .get(&group.id, GOALS, goal)
            .await?
            .map(|goal| -> Result<RequestGoal, RequestError> {
                Ok(RequestGoal {
                    id: goal.id().to_string(),
                    title: text(&goal, "title")?.unwrap_or_default(),
                    in_focus: text(&goal, "status")?.as_deref() == Some("focus"),
                })
            })
            .transpose()?,
        None => None,
    };
    let comments = thread(opened, group, object.id())
        .await?
        .iter()
        .filter(|e| e.kind == "comment")
        .count();
    Ok(Request {
        id: object.id().to_string(),
        key: text(object, "key")?.unwrap_or_default(),
        title: text(object, "title")?.unwrap_or_default(),
        from,
        to,
        direction,
        status: text(object, "status")?
            .and_then(|s| s.parse().ok())
            .unwrap_or(RequestStatus::Open),
        conflict: None,
        goal,
        opened_by: text(object, "openedBy")?.unwrap_or_default(),
        opened_at: text(object, "openedAt")?.unwrap_or_default(),
        status_at: text(object, "statusAt")?.unwrap_or_default(),
        comments: u32::try_from(comments).unwrap_or(u32::MAX),
    })
}

/// The thread of the request `id`, by `at`, then object id.
async fn thread(
    opened: &Opened,
    group: &Group<'_>,
    id: ObjectId,
) -> Result<Vec<ThreadEntry>, RequestError> {
    let objects = opened
        .find(&group.id, COMMENTS, BY_REQUEST, vec![Value::from(id)])
        .await?;
    let mut entries = Vec::new();
    for object in objects.iter().filter(|o| !o.deleted()) {
        entries.push(entry_of(object)?);
    }
    entries.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.id.cmp(&b.id)));
    Ok(entries)
}

/// The thread entry `object`.
pub(super) fn entry_of(object: &Object) -> Result<ThreadEntry, RequestError> {
    Ok(ThreadEntry {
        id: object.id().to_string(),
        kind: text(object, "kind")?.unwrap_or_default(),
        status: text(object, "status")?.and_then(|s| s.parse().ok()),
        body: text(object, "body")?.unwrap_or_default(),
        author: text(object, "author")?.unwrap_or_default(),
        at: text(object, "at")?.unwrap_or_default(),
    })
}

/// The tickets of the repository space of `own`, when the database holds it, whose `request`
/// names the request `id`; `None` when it does not hold that space. A database that holds several
/// repository spaces, as a browser's does, reads the one of the repository it acts for.
async fn tickets(
    opened: &Opened,
    group: &Group<'_>,
    own: &Repository,
    request: &Request,
    id: ObjectId,
) -> Result<Option<Vec<RequestTicket>>, RequestError> {
    let Some(space) = opened
        .spaces()
        .iter()
        .find(|(space, held)| {
            held.is_some()
                && opened.kind(space) == Some(SpaceKind::Repository)
                && space.to_string() == own.space
        })
        .map(|(space, _)| *space)
    else {
        return Ok(None);
    };
    let relation = if request.to.space == space.to_string() {
        "serves"
    } else {
        "waits"
    };
    let reference = Reference::new(group.id.0, id);
    let found = requested(opened, &space, reference).await?;
    Ok(Some(
        found
            .into_iter()
            .map(|t| RequestTicket {
                id: t.id,
                title: t.title,
                relation: relation.to_owned(),
                done: Some(t.done),
                on_main: t.on_main,
            })
            .collect(),
    ))
}

fn text(object: &Object, field: &str) -> Result<Option<String>, RequestError> {
    Ok(object.get::<&str>(field)?.map(str::to_owned))
}
