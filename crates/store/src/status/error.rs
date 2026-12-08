//! Why a status draft could not be gathered (RFC 0007, "Writing a note"): every refusal names its
//! problem.

use std::fmt;

use crate::decisions::DecisionError;
use crate::goals::GoalError;
use crate::tickets::TicketError;

/// Why a status draft was refused, or could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusError {
    /// An option that takes a time, such as `since`, is not an RFC 3339 time.
    NotATime { field: &'static str, text: String },
    /// `date` is not a calendar date written `YYYY-MM-DD`.
    NotADate { text: String },
    /// The time zone is not a known IANA zone.
    UnknownTimeZone { zone: String },
    /// `since` is not before `until`.
    SinceNotBeforeUntil { since: String, until: String },
    /// The tickets could not be read.
    Ticket(TicketError),
    /// The decisions could not be read.
    Decision(DecisionError),
    /// The goals in focus could not be read.
    Goal(GoalError),
    /// The local database failed.
    Database { message: String },
}

impl StatusError {
    /// The error's code, snake_case, as `nxs` prints it.
    pub fn code(&self) -> &'static str {
        match self {
            StatusError::NotATime { .. } => "not_a_time",
            StatusError::NotADate { .. } => "not_a_date",
            StatusError::UnknownTimeZone { .. } => "unknown_time_zone",
            StatusError::SinceNotBeforeUntil { .. } => "since_not_before_until",
            StatusError::Ticket(_) => "ticket",
            StatusError::Decision(_) => "decision",
            StatusError::Goal(_) => "goal",
            StatusError::Database { .. } => "database",
        }
    }
}

impl fmt::Display for StatusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StatusError::NotATime { field, text } => {
                write!(f, "{field} is not an RFC 3339 time: {text}")
            }
            StatusError::NotADate { text } => {
                write!(f, "date is not a calendar date written YYYY-MM-DD: {text}")
            }
            StatusError::UnknownTimeZone { zone } => {
                write!(f, "the time zone is not a known IANA zone: {zone}")
            }
            StatusError::SinceNotBeforeUntil { since, until } => {
                write!(f, "since ({since}) is not before until ({until})")
            }
            StatusError::Ticket(e) => e.fmt(f),
            StatusError::Decision(e) => e.fmt(f),
            StatusError::Goal(e) => e.fmt(f),
            StatusError::Database { message } => write!(f, "the database failed: {message}"),
        }
    }
}

impl std::error::Error for StatusError {}

impl From<TicketError> for StatusError {
    fn from(e: TicketError) -> Self {
        StatusError::Ticket(e)
    }
}

impl From<DecisionError> for StatusError {
    fn from(e: DecisionError) -> Self {
        StatusError::Decision(e)
    }
}

impl From<GoalError> for StatusError {
    fn from(e: GoalError) -> Self {
        StatusError::Goal(e)
    }
}

impl From<nocentraldb::Error> for StatusError {
    fn from(e: nocentraldb::Error) -> Self {
        StatusError::Database {
            message: e.to_string(),
        }
    }
}
