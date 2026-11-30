//! Why a request could not be created, read or commented on.

use std::fmt;

use super::CoordinationError;
use crate::tickets::keys::KeyError;
use crate::tickets::TicketError;
use crate::write::WriteError;

/// Why a request could not be created, read or commented on. A refusal writes nothing.
#[derive(Debug)]
pub enum RequestError {
    /// The coordination space is not named or not held, or a repository name names no record or
    /// two.
    Repository(CoordinationError),
    /// The repository acted for has no record in the coordination space.
    NotInGroup { space: String },
    /// The repository asked has left the group, so it takes no new request.
    RepositoryLeft { name: String },
    /// The member runs as a role session, which is not a member of the coordination space and
    /// runs no request command (RFC 0009, "Members and roles"). `role` is its role record's.
    RoleSession { role: Option<String> },
    /// A required field is missing or blank.
    Missing { field: &'static str },
    /// The title holds a line break.
    TitleNotOneLine,
    /// No goal of the coordination space has the key or object id.
    GoalNotFound { goal: String },
    /// No request of the coordination space has the key or object id.
    RequestNotFound { request: String },
    /// A key could not be minted, or one names two objects.
    Key(KeyError),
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
            RequestError::RequestNotFound { request } => write!(
                f,
                "no request of the coordination space has the key or id {request}"
            ),
            RequestError::Key(e) => e.fmt(f),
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
        RequestError::Database {
            message: e.to_string(),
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
