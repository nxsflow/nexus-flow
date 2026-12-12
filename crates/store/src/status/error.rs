//! Why a status draft could not be gathered (RFC 0007, "Writing a note"): every refusal names its
//! problem.

use std::fmt;

use super::health::Health;
use super::note::NoteRef;
use super::secrets::SecretInNote;
use crate::decisions::DecisionError;
use crate::goals::GoalError;
use crate::space_kind::WrongSpace;
use crate::tickets::TicketError;
use crate::write::WriteError;

/// Why a status draft or a note was refused, or could not be read or written.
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
    /// A text of the note holds a secret by a known pattern.
    SecretInNote(SecretInNote),
    /// The member that writes holds no role that writes notes: `pm`, `owner` or `developer`.
    WriterNotAllowed { role: Option<String> },
    /// The writer's health differs from the computed one, and no `health_why` says why.
    OverrideNeedsReason {
        health: Health,
        computed: Option<Health>,
    },
    /// A field that must hold text is empty.
    Empty { field: String },
    /// A field that is one line holds a line break.
    NotOneLine { field: String },
    /// A field holds more characters than its limit.
    TooLong { field: String, limit: usize },
    /// A line's kind is one this version does not know, and so cannot write.
    UnknownKind { field: String },
    /// A line's target names nothing this note can point at.
    UnknownTarget { field: String, text: String },
    /// No space the member holds, other than the repository space, holds an object of a line's
    /// kind with the key given for its `elsewhere` target.
    KeyNotFound { field: String, key: String },
    /// Two or more objects of a line's kind hold the key given for its `elsewhere` target, in
    /// one space or in several; `targets` lists each as `<space id>/<object id>`.
    AmbiguousKey {
        field: String,
        key: String,
        targets: Vec<String>,
    },
    /// A pull request is not an `https` URL.
    NotAnHttpsUrl { field: String, text: String },
    /// `corrects` names no note of this space.
    UnknownNote { id: String },
    /// `corrects` names a note of another date.
    CorrectsOtherDate {
        id: String,
        date: String,
        expected: String,
    },
    /// No note of the space, or of the spaces read, is the one asked for: a date without a note,
    /// an object id of no note, or no note at all.
    NoNote { key: String },
    /// Two or more notes of one day are uncorrected, so the day's note is not one; `notes` lists
    /// each, in the order `byDate` reads them.
    AmbiguousNote { date: String, notes: Vec<NoteRef> },
    /// The space takes no status collection, such as a coordination space.
    WrongSpace(WrongSpace),
    /// The note could not be written.
    Write(WriteError),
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
            StatusError::SecretInNote(e) => e.code(),
            StatusError::WriterNotAllowed { .. } => "status_writer_not_allowed",
            StatusError::OverrideNeedsReason { .. } => "health_override_needs_reason",
            StatusError::Empty { .. } => "empty",
            StatusError::NotOneLine { .. } => "not_one_line",
            StatusError::TooLong { .. } => "too_long",
            StatusError::UnknownKind { .. } => "unknown_kind",
            StatusError::UnknownTarget { .. } => "unknown_target",
            StatusError::KeyNotFound { .. } => "not_found",
            StatusError::AmbiguousKey { .. } => "ambiguous_key",
            StatusError::NotAnHttpsUrl { .. } => "not_an_https_url",
            StatusError::UnknownNote { .. } => "unknown_note",
            StatusError::CorrectsOtherDate { .. } => "corrects_other_date",
            StatusError::NoNote { .. } => "not_found",
            StatusError::AmbiguousNote { .. } => "ambiguous_note",
            StatusError::WrongSpace(e) => e.code().unwrap_or("wrong_space"),
            StatusError::Write(_) => "write",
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
            StatusError::SecretInNote(e) => e.fmt(f),
            StatusError::WriterNotAllowed { role } => write!(
                f,
                "status_writer_not_allowed: only a member with the role pm, owner or developer \
                 writes a note; this member's role is {}",
                role.as_deref().unwrap_or("none")
            ),
            StatusError::OverrideNeedsReason { health, computed } => write!(
                f,
                "health_override_needs_reason: the health {} differs from the computed {}; \
                 say why in health_why",
                health.as_str(),
                computed.map_or("none", Health::as_str)
            ),
            StatusError::Empty { field } => write!(f, "{field} is empty"),
            StatusError::NotOneLine { field } => write!(f, "{field} is not one line"),
            StatusError::TooLong { field, limit } => {
                write!(f, "{field} is longer than {limit} characters")
            }
            StatusError::UnknownKind { field } => {
                write!(
                    f,
                    "{field} is a kind this version does not know, so it cannot write it"
                )
            }
            StatusError::UnknownTarget { field, text } => {
                write!(f, "{field} names nothing a note can point at: {text}")
            }
            StatusError::KeyNotFound { field, key } => write!(
                f,
                "{field} names the key {key}, which no space this member holds resolves"
            ),
            StatusError::AmbiguousKey {
                field,
                key,
                targets,
            } => write!(
                f,
                "ambiguous_key: {field} names the key {key}, which more than one object holds: \
                 {}; name one by its space and id",
                targets.join(", ")
            ),
            StatusError::NotAnHttpsUrl { field, text } => {
                write!(f, "{field} is not an https URL: {text}")
            }
            StatusError::UnknownNote { id } => {
                write!(f, "corrects names no note of this space: {id}")
            }
            StatusError::CorrectsOtherDate { id, date, expected } => write!(
                f,
                "corrects names the note {id} of {date}, not one of {expected}"
            ),
            StatusError::NoNote { key } => write!(f, "no note {key}"),
            StatusError::AmbiguousNote { date, notes } => write!(
                f,
                "ambiguous_note: {} notes of {date} are uncorrected: {}; name one by its id",
                notes.len(),
                notes
                    .iter()
                    .map(|n| format!("{} ({})", n.id, n.headline))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            StatusError::WrongSpace(e) => e.fmt(f),
            StatusError::Write(e) => e.fmt(f),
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

impl From<SecretInNote> for StatusError {
    fn from(e: SecretInNote) -> Self {
        StatusError::SecretInNote(e)
    }
}

impl From<WrongSpace> for StatusError {
    fn from(e: WrongSpace) -> Self {
        StatusError::WrongSpace(e)
    }
}

impl From<WriteError> for StatusError {
    fn from(e: WriteError) -> Self {
        match e {
            WriteError::WrongSpace(e) => StatusError::WrongSpace(e),
            e => StatusError::Write(e),
        }
    }
}
