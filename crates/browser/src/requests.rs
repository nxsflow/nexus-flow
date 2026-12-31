//! The requests between repositories in the browser package (RFC 0009; NXS-676):
//! `requests(spaceId, repository, filter?)` and `request(spaceId, repository, request)` read the
//! requests of a coordination space as the repository the page names sees them, and the four
//! decisions and `requestComment` write as `nxs request accept`, `decline`, `done`, `reopen` and
//! `comment` do, on the person's device the browser is, through the seam's
//! `Engine::request_transition` and `Engine::request_comment`.
//!
//! The page names the repository it acts for by its record's name, as `repositories(spaceId)`
//! lists it; a name no record of the space holds is `invalid`. A request and a thread entry name
//! their author as the board does, a [`Person`] by tag, role and kind of member, never by a member
//! id. `transitions` lists what the named repository may take on the request now: RFC 0009's
//! table from its status, the receiving side's verbs where it is the request's `to`, and `reopen`
//! where it is its `from`. A space that is no coordination space holds no requests: the reads
//! answer none, and a write is `not-found`, with no word of `nxs` or `nexus-flow.toml`.

use nexus_flow_facade::{
    Direction, Engine, Error, Member, Repository, Request, RequestDetail, RequestError,
    RequestFilter, RequestStatus, RequestTransition, SpaceId, ThreadEntry,
};
use serde::{Deserialize, Serialize};

use crate::owners_board::{coordination, RepositoryItem};
use crate::{failure, member, rejection, Failure, Person, Rejection};

/// The filter `requests` takes: `direction`, `incoming` or `outgoing`, for one side only;
/// `status`, the statuses to give, by default `open` and `accepted`; `all` for every request of
/// the space, not only the named repository's.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestQuery {
    #[serde(default)]
    pub direction: Option<String>,
    #[serde(default)]
    pub status: Vec<String>,
    #[serde(default)]
    pub all: bool,
}

/// A write on a request: one of RFC 0009's four transitions, or a comment. `decline` and
/// `reopen` need a reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequestWrite {
    Accept { comment: Option<String> },
    Decline { reason: String },
    Done { comment: Option<String> },
    Reopen { reason: String },
    Comment { body: String },
}

/// A goal a request serves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestGoalItem {
    pub id: String,
    pub title: String,
    pub in_focus: bool,
}

/// A request as the package's `Request` has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestItem {
    pub id: String,
    pub key: String,
    pub title: String,
    pub from: RepositoryItem,
    pub to: RepositoryItem,
    /// `incoming`, `outgoing` or `other`, as the named repository sees it.
    pub direction: &'static str,
    pub status: &'static str,
    /// `None` until NoCentralDB can tell (NEX-209).
    pub conflict: Option<bool>,
    pub goal: Option<RequestGoalItem>,
    pub opened_by: Person,
    pub opened_at: String,
    pub status_at: String,
    /// The thread entries of kind `comment`.
    pub comments: u32,
    /// What the named repository may take now, in the order `accept`, `decline`, `done`,
    /// `reopen`.
    pub transitions: Vec<&'static str>,
}

/// An entry of a request's thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ThreadEntryItem {
    pub id: String,
    /// `comment`, or `status` for the record of a status change.
    pub kind: String,
    /// For `kind: status`, the new status.
    pub status: Option<&'static str>,
    pub body: String,
    pub author: Person,
    pub at: String,
}

/// A ticket of the named repository's that names the request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestTicketItem {
    pub id: String,
    pub title: String,
    /// `serves` or `waits`.
    pub relation: String,
    pub done: Option<bool>,
    /// Always `None`: a browser has no checkout to tell what is on main.
    pub on_main: Option<bool>,
}

/// A request as the package's `RequestDetail` has it: the request, its body, its thread oldest
/// first, whose `status` entries are its history, and the named repository's tickets for it,
/// `None` when the browser does not hold that repository's space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RequestDetailItem {
    #[serde(flatten)]
    pub request: RequestItem,
    pub body: String,
    pub thread: Vec<ThreadEntryItem>,
    pub tickets: Option<Vec<RequestTicketItem>>,
}

/// What `requests(spaceId, repository, filter)` answers: the requests `query` names as the
/// repository named `repository` sees them, requests that serve a goal in focus first, then the
/// oldest first; none for a space that is no coordination space.
pub async fn requests_of(
    engine: &mut Engine,
    space: SpaceId,
    repository: &str,
    query: &RequestQuery,
) -> Result<Vec<RequestItem>, Rejection> {
    let filter = filter(query)?;
    if !coordination(engine, space)
        .await
        .map_err(|e| rejection(&e))?
    {
        return Ok(Vec::new());
    }
    let own = record(engine, repository).await?;
    let requests = engine
        .requests(&own, &filter)
        .await
        .map_err(|e| rejection(&e))?;
    let members = engine.members().await.map_err(|e| rejection(&e))?;
    Ok(requests
        .iter()
        .map(|r| request_item(r, &own, &members))
        .collect())
}

/// What `request(spaceId, repository, request)` answers: the request `request` names, by key or
/// object id, with its body, thread and tickets, as the repository named `repository` sees it;
/// `None` for a request the space does not hold and for a space that is no coordination space.
pub async fn request_of(
    engine: &mut Engine,
    space: SpaceId,
    repository: &str,
    request: &str,
) -> Result<Option<RequestDetailItem>, Rejection> {
    if !coordination(engine, space)
        .await
        .map_err(|e| rejection(&e))?
    {
        return Ok(None);
    }
    let own = record(engine, repository).await?;
    match engine.request(&own, request).await {
        Ok(detail) => detail_item(engine, &detail, &own).await.map(Some),
        Err(Error::Request(RequestError::RequestNotFound { .. })) => Ok(None),
        Err(e) if failure(&e).kind == "not-found" => Ok(None),
        Err(e) => Err(rejection(&e)),
    }
}

/// Runs `write` on the request `request` names in the coordination space `space`, acting for the
/// repository named `repository`, and answers the request as `request` does. A refusal writes
/// nothing; on a space that is no coordination space a write is `not-found`.
pub async fn request_write(
    engine: &mut Engine,
    space: SpaceId,
    repository: &str,
    request: &str,
    write: RequestWrite,
) -> Result<RequestDetailItem, Rejection> {
    if !coordination(engine, space)
        .await
        .map_err(|e| rejection(&e))?
    {
        return Err(rejection(&Error::Request(RequestError::RequestNotFound {
            request: request.to_owned(),
        })));
    }
    let own = record(engine, repository).await?;
    let (transition, text) = match &write {
        RequestWrite::Accept { comment } => (RequestTransition::Accept, comment.as_deref()),
        RequestWrite::Decline { reason } => (RequestTransition::Decline, Some(reason.as_str())),
        RequestWrite::Done { comment } => (RequestTransition::Done, comment.as_deref()),
        RequestWrite::Reopen { reason } => (RequestTransition::Reopen, Some(reason.as_str())),
        RequestWrite::Comment { body } => {
            if body.trim().is_empty() {
                return Err(invalid("a comment needs a body"));
            }
            let detail = engine
                .request_comment(&own, request, body)
                .await
                .map_err(|e| rejection(&e))?;
            return detail_item(engine, &detail, &own).await;
        }
    };
    let detail = engine
        .request_transition(&own, request, transition, text)
        .await
        .map_err(|e| rejection(&e))?;
    detail_item(engine, &detail, &own).await
}

/// The seam's filter for `query`; a direction or status the package does not know is `invalid`.
fn filter(query: &RequestQuery) -> Result<RequestFilter, Rejection> {
    let direction = match query.direction.as_deref() {
        None => None,
        Some("incoming") => Some(Direction::Incoming),
        Some("outgoing") => Some(Direction::Outgoing),
        Some(other) => {
            return Err(invalid(&format!(
                "{other:?} is no direction: give incoming or outgoing"
            )))
        }
    };
    let statuses = query
        .status
        .iter()
        .map(|s| {
            s.parse::<RequestStatus>().map_err(|_| {
                invalid(&format!(
                    "{s:?} is no request status: give open, accepted, declined or done"
                ))
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(RequestFilter {
        direction,
        statuses,
        all: query.all,
    })
}

/// Every request of the coordination space `space`, of every status, as its first repository
/// record sees it, for `onChange` to compare; none for a space that is no coordination space.
pub(crate) async fn every_request(
    engine: &mut Engine,
    space: SpaceId,
) -> Result<Vec<Request>, Error> {
    if !coordination(engine, space).await? {
        return Ok(Vec::new());
    }
    let Some(first) = engine.repositories().await?.into_iter().next() else {
        return Ok(Vec::new());
    };
    let every = RequestFilter {
        direction: None,
        statuses: RequestStatus::ALL.to_vec(),
        all: true,
    };
    engine.requests(&first, &every).await
}

/// The record of the coordination space named `name`; `invalid` when the space holds none.
async fn record(engine: &Engine, name: &str) -> Result<Repository, Rejection> {
    engine
        .repositories()
        .await
        .map_err(|e| rejection(&e))?
        .into_iter()
        .find(|r| r.name == name)
        .ok_or_else(|| {
            invalid(&format!(
                "the coordination space holds no repository named {name:?}: give one repositories() lists"
            ))
        })
}

fn invalid(message: &str) -> Rejection {
    Rejection::from(Failure {
        kind: "invalid",
        message: message.to_owned(),
        code: None,
    })
}

fn repository_item(repository: &Repository) -> RepositoryItem {
    RepositoryItem {
        name: repository.name.clone(),
        space: repository.space.clone(),
        left: repository.left,
        ticket_link: repository.ticket_link.clone(),
    }
}

/// The transitions `own` may take on `request` now, by RFC 0009's table; none once `own` has left
/// the coordination, which the store refuses every change for (NXS-679).
fn transitions(request: &Request, own: &Repository) -> Vec<&'static str> {
    if own.left {
        return Vec::new();
    }
    RequestTransition::ALL
        .into_iter()
        .filter(|t| t.from_status(request.status).is_some())
        .filter(|t| {
            let side = if t.by_receiving_side() {
                &request.to
            } else {
                &request.from
            };
            side.space == own.space
        })
        .map(RequestTransition::as_str)
        .collect()
}

fn request_item(request: &Request, own: &Repository, members: &[Member]) -> RequestItem {
    RequestItem {
        id: request.id.clone(),
        key: request.key.clone(),
        title: request.title.clone(),
        from: repository_item(&request.from),
        to: repository_item(&request.to),
        direction: request.direction.as_str(),
        status: request.status.as_str(),
        conflict: request.conflict,
        goal: request.goal.as_ref().map(|g| RequestGoalItem {
            id: g.id.clone(),
            title: g.title.clone(),
            in_focus: g.in_focus,
        }),
        opened_by: member(&request.opened_by, members),
        opened_at: request.opened_at.clone(),
        status_at: request.status_at.clone(),
        comments: request.comments,
        transitions: transitions(request, own),
    }
}

fn entry_item(entry: &ThreadEntry, members: &[Member]) -> ThreadEntryItem {
    ThreadEntryItem {
        id: entry.id.clone(),
        kind: entry.kind.clone(),
        status: entry.status.map(RequestStatus::as_str),
        body: entry.body.clone(),
        author: member(&entry.author, members),
        at: entry.at.clone(),
    }
}

async fn detail_item(
    engine: &Engine,
    detail: &RequestDetail,
    own: &Repository,
) -> Result<RequestDetailItem, Rejection> {
    let members = engine.members().await.map_err(|e| rejection(&e))?;
    Ok(RequestDetailItem {
        request: request_item(&detail.request, own, &members),
        body: detail.body.clone(),
        thread: detail
            .thread
            .iter()
            .map(|e| entry_item(e, &members))
            .collect(),
        tickets: detail.tickets.as_ref().map(|tickets| {
            tickets
                .iter()
                .map(|t| RequestTicketItem {
                    id: t.id.clone(),
                    title: t.title.clone(),
                    relation: t.relation.clone(),
                    done: t.done,
                    on_main: None,
                })
                .collect()
        }),
    })
}
