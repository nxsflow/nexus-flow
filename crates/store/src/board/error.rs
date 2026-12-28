//! Why an entry could not be posted, read or changed, and why a ticket link was refused (RFC 0014,
//! "Commands": the errors).

use std::fmt;

use super::{BoardAction, EntryState};
use crate::requests::{CoordinationError, RequestError};
use crate::space_kind::WrongSpace;
use crate::tickets::keys::KeyError;
use crate::tickets::TicketError;
use crate::write::WriteError;

/// Why a board command was refused or failed. A refusal writes nothing.
#[derive(Debug)]
pub enum BoardError {
    /// Only a person's device takes this action (`board_change_needs_a_person`).
    ChangeNeedsAPerson { action: BoardAction },
    /// Only the posting side takes this action on the entry (`board_not_your_entry`).
    NotYourEntry { action: BoardAction },
    /// A role session neither reads nor writes the board until its copies exist (`board_read_only`).
    ReadOnly,
    /// A ticket `nxs` cannot resolve needs `--goal` or `--no-goal` (`goal_required`).
    GoalRequired,
    /// The rule has no row for the change from the entry's state.
    TransitionNotAllowed {
        entry: String,
        state: EntryState,
        change: &'static str,
    },
    /// A ticket link that does not start with `https://` or holds no `{ticket}`.
    TicketLinkInvalid { text: String },
    /// A post names no kind: none of `--pr`, `--ticket` and `--url`.
    KindMissing,
    /// A post names two kinds: `--url` with `--pr` or `--ticket`.
    KindAmbiguous,
    /// A required text is missing or blank.
    Missing { field: &'static str },
    /// A text that must be one line holds a line break.
    NotOneLine { field: &'static str },
    /// A priority outside 0 to 4.
    PriorityInvalid { priority: i64 },
    /// A pull request number below 1.
    PrInvalid { pr: i64 },
    /// No goal of the coordination space has the key or object id.
    GoalNotFound { goal: String },
    /// No entry of the coordination space has the key or object id.
    EntryNotFound { entry: String },
    /// The coordination space is not named or not held, or the repository acted for has no
    /// record in it.
    Repository(RequestError),
    /// A key could not be minted, or one names two objects.
    Key(KeyError),
    /// The ticket a post names could not be read.
    Ticket(TicketError),
    /// The store refused the write: the collection does not belong in the space's kind.
    WrongSpace(WrongSpace),
    /// The database failed.
    Database { message: String },
}

impl BoardError {
    /// The error's code, as `nxs` prints it.
    pub fn code(&self) -> &'static str {
        match self {
            BoardError::ChangeNeedsAPerson { .. } => "board_change_needs_a_person",
            BoardError::NotYourEntry { .. } => "board_not_your_entry",
            BoardError::ReadOnly => "board_read_only",
            BoardError::GoalRequired => "goal_required",
            BoardError::TransitionNotAllowed { .. } => "board_transition_not_allowed",
            BoardError::TicketLinkInvalid { .. } => "ticket_link_invalid",
            BoardError::KindMissing => "kind_missing",
            BoardError::KindAmbiguous => "kind_ambiguous",
            BoardError::Missing { .. } => "missing",
            BoardError::NotOneLine { .. } => "not_one_line",
            BoardError::PriorityInvalid { .. } => "priority_invalid",
            BoardError::PrInvalid { .. } => "pr_invalid",
            BoardError::GoalNotFound { .. } => "goal_not_found",
            BoardError::EntryNotFound { .. } => "entry_not_found",
            BoardError::Repository(_) => "repository",
            BoardError::Key(_) => "key",
            BoardError::Ticket(_) => "ticket",
            BoardError::WrongSpace(e) => e.code().unwrap_or("wrong_space"),
            BoardError::Database { .. } => "database",
        }
    }

    /// The entry's state, for `board_transition_not_allowed`.
    pub fn state(&self) -> Option<EntryState> {
        match self {
            BoardError::TransitionNotAllowed { state, .. } => Some(*state),
            _ => None,
        }
    }
}

fn verb(action: BoardAction) -> &'static str {
    match action {
        BoardAction::Post => "post an entry",
        BoardAction::Reply => "reply",
        BoardAction::Done => "mark this entry done",
        BoardAction::Reopen => "reopen an entry",
        BoardAction::Close => "close this entry",
        BoardAction::Priority => "move an entry's priority",
    }
}

impl fmt::Display for BoardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BoardError::ChangeNeedsAPerson { action } => write!(
                f,
                "only a person may {}: ask the owner, who does it on the board",
                verb(*action)
            ),
            BoardError::NotYourEntry { action } => write!(
                f,
                "only the posting repository or a person may {}: tell that repository's pm",
                verb(*action)
            ),
            BoardError::ReadOnly => f.write_str(
                "the board is not available in a role session yet: ask your pm, which reads and writes it",
            ),
            BoardError::GoalRequired => f.write_str(
                "nxs cannot resolve this ticket, so it cannot take its goal: name it with --goal <goal>, or post with --no-goal",
            ),
            BoardError::TransitionNotAllowed {
                entry,
                state,
                change,
            } => write!(
                f,
                "the entry {entry} is {state}, and {change} is not allowed from {state}: done and close take an open entry, reopen a done one"
            ),
            BoardError::TicketLinkInvalid { text } => write!(
                f,
                "{text:?} is no ticket link: one starts with https:// and holds {{ticket}}, such as https://linear.app/<workspace>/issue/{{ticket}}"
            ),
            BoardError::KindMissing => {
                f.write_str("an entry names a pull request (--pr), a ticket (--ticket) or a link (--url)")
            }
            BoardError::KindAmbiguous => {
                f.write_str("an entry names --url alone, or --pr and --ticket: not both kinds")
            }
            BoardError::Missing { field } => write!(f, "the entry's {field} is missing"),
            BoardError::NotOneLine { field } => write!(f, "the entry's {field} must be one line"),
            BoardError::PriorityInvalid { priority } => {
                write!(f, "{priority} is no priority: one of P0 to P4")
            }
            BoardError::PrInvalid { pr } => write!(f, "{pr} is no pull request number"),
            BoardError::GoalNotFound { goal } => {
                write!(f, "no goal of the coordination space has the key or id {goal}")
            }
            BoardError::EntryNotFound { entry } => {
                write!(f, "no entry of the board has the key or id {entry}")
            }
            BoardError::Repository(e) => e.fmt(f),
            BoardError::Key(e) => e.fmt(f),
            BoardError::Ticket(e) => e.fmt(f),
            BoardError::WrongSpace(e) => e.fmt(f),
            BoardError::Database { message } => f.write_str(message),
        }
    }
}

impl std::error::Error for BoardError {}

impl From<RequestError> for BoardError {
    fn from(e: RequestError) -> Self {
        BoardError::Repository(e)
    }
}

impl From<CoordinationError> for BoardError {
    fn from(e: CoordinationError) -> Self {
        BoardError::Repository(RequestError::Repository(e))
    }
}

impl From<KeyError> for BoardError {
    fn from(e: KeyError) -> Self {
        BoardError::Key(e)
    }
}

impl From<TicketError> for BoardError {
    fn from(e: TicketError) -> Self {
        BoardError::Ticket(e)
    }
}

impl From<crate::goals::GoalError> for BoardError {
    fn from(e: crate::goals::GoalError) -> Self {
        BoardError::Database {
            message: e.to_string(),
        }
    }
}

impl From<WriteError> for BoardError {
    fn from(e: WriteError) -> Self {
        match e {
            WriteError::WrongSpace(e) => BoardError::WrongSpace(e),
            e => BoardError::Database {
                message: e.to_string(),
            },
        }
    }
}

impl From<nocentraldb::Error> for BoardError {
    fn from(e: nocentraldb::Error) -> Self {
        BoardError::Database {
            message: e.to_string(),
        }
    }
}
