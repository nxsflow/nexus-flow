//! Why a request could not be created, read, commented on, moved to another status or linked to a
//! ticket.

use std::fmt;

use super::{CoordinationError, RequestStatus, RequestTransition};
use crate::space_kind::WrongSpace;
use crate::tickets::keys::KeyError;
use crate::tickets::TicketError;
use crate::write::WriteError;

/// Why a request could not be created, read, commented on or moved to another status. A refusal writes nothing.
#[derive(Debug)]
pub enum RequestError {
    /// The coordination space is not named or not held, or a repository name names no record or
    /// two.
    Repository(CoordinationError),
    /// The repository acted for has no record in the coordination space.
    NotInGroup { space: String },
    /// The repository asked has left the group, so it takes no new request.
    RepositoryLeft { name: String },
    /// The repository acted for has left the group, so it no longer changes its requests: no
    /// create, transition or comment (NXS-679).
    ActingRepositoryLeft { name: String },
    /// The member runs as a role session, which is not a member of the coordination space and
    /// runs no request command (RFC 0009, "Members and roles"). `role` is its role record's.
    RoleSession { role: Option<String> },
    /// A required field is missing or blank.
    Missing { field: &'static str },
    /// The title holds a line break.
    TitleNotOneLine,
    /// No goal of the coordination space has the key or object id.
    GoalNotFound { goal: String },
    /// The key or object id names a goal of the repository space: a request serves a coordination
    /// goal only (RFC 0013, "Goals"). `key` and `title` are the goal's.
    RepositoryGoal { key: String, title: String },
    /// No request of the coordination space has the key or object id.
    RequestNotFound { request: String },
    /// `nxs`'s rule has no row for the transition from the request's status, or, with `by_side`,
    /// the row is the other side's (RFC 0009, "Status"). `request` is the request's key.
    TransitionNotAllowed {
        request: String,
        status: RequestStatus,
        transition: RequestTransition,
        by_side: bool,
    },
    /// A key could not be minted, or one names two objects.
    Key(KeyError),
    /// The ticket a link or an unlink names could not be read or written.
    Ticket(TicketError),
    /// The ticket an unlink names is linked to no request.
    NotLinked { ticket: String },
    /// The store refused the write: the collection does not belong in the space's kind.
    WrongSpace(WrongSpace),
    /// The store refused the write, or the database failed.
    Database { message: String },
}

impl fmt::Display for RequestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RequestError::Repository(e) => e.fmt(f),
            RequestError::NotInGroup { space } => write!(
                f,
                "the coordination space holds no record of this repository (space {space}): join it with nxs space join-coordination <space id>"
            ),
            RequestError::RepositoryLeft { name } => write!(
                f,
                "the repository {name} has left the coordination space and takes no new request"
            ),
            RequestError::ActingRepositoryLeft { name } => write!(
                f,
                "the repository {name} has left the coordination space and no longer changes its requests"
            ),
            RequestError::RoleSession { role } => write!(
                f,
                "a role session runs no request command: it is not a member of the coordination space, and its pm reads and writes the requests{}",
                role.as_deref()
                    .map(|role| format!(" (this session's role is {role})"))
                    .unwrap_or_default()
            ),
            RequestError::Missing { field } => write!(f, "the request's {field} is missing"),
            RequestError::TitleNotOneLine => f.write_str("the request's title must be one line"),
            RequestError::GoalNotFound { goal } => {
                write!(f, "no goal of the coordination space has the key or id {goal}")
            }
            RequestError::RepositoryGoal { key, title } => write!(
                f,
                "{key} {title:?} is a goal of the repository space: a request takes a coordination goal only; move it first with nxs goal move {key} --consumer <repository>"
            ),
            RequestError::RequestNotFound { request } => write!(
                f,
                "no request of the coordination space has the key or id {request}"
            ),
            RequestError::TransitionNotAllowed {
                request,
                status,
                transition,
                by_side: false,
            } => write!(
                f,
                "the request {request} is {status}, and {transition} is not allowed from {status}: accept takes an open request, decline an open or accepted one, done an accepted one, and reopen a declined or done one"
            ),
            RequestError::TransitionNotAllowed {
                request,
                status,
                transition,
                by_side: true,
            } => write!(
                f,
                "only the {} side may {transition} the request {request}, which is {status}, and this repository is not it",
                if transition.by_receiving_side() {
                    "receiving"
                } else {
                    "requesting"
                }
            ),
            RequestError::Key(e) => e.fmt(f),
            RequestError::Ticket(e) => e.fmt(f),
            RequestError::NotLinked { ticket } => {
                write!(f, "the ticket {ticket} is linked to no request")
            }
            RequestError::WrongSpace(e) => e.fmt(f),
            RequestError::Database { message } => f.write_str(message),
        }
    }
}

impl std::error::Error for RequestError {}

impl From<CoordinationError> for RequestError {
    fn from(e: CoordinationError) -> Self {
        RequestError::Repository(e)
    }
}

impl From<KeyError> for RequestError {
    fn from(e: KeyError) -> Self {
        RequestError::Key(e)
    }
}

impl From<TicketError> for RequestError {
    fn from(e: TicketError) -> Self {
        RequestError::Database {
            message: e.to_string(),
        }
    }
}

impl From<WriteError> for RequestError {
    fn from(e: WriteError) -> Self {
        match e {
            WriteError::WrongSpace(e) => RequestError::WrongSpace(e),
            e => RequestError::Database {
                message: e.to_string(),
            },
        }
    }
}

impl From<nocentraldb::Error> for RequestError {
    fn from(e: nocentraldb::Error) -> Self {
        RequestError::Database {
            message: e.to_string(),
        }
    }
}
