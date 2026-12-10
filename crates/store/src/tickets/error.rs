//! Why a ticket or a note could not be created or read.

use std::fmt;

use super::keys::KeyError;
use crate::goals::GoalError;
use crate::id::SpaceId;
use crate::members::MemberError;
use crate::space_kind::WrongSpace;
use crate::write::WriteError;

/// Why a ticket or a note could not be created or read. A refusal writes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TicketError {
    /// A required field is missing or blank.
    Missing { field: &'static str },
    /// The title holds a line break.
    TitleNotOneLine,
    /// The type is none of the six.
    NotAType { text: String },
    /// The priority is neither `P0` to `P4` nor `0` to `4`.
    NotAPriority { text: String },
    /// A time is not RFC 3339.
    NotATime { field: &'static str, text: String },
    /// The assignee has neither the prefix `member:` nor `account:`, or nothing after it.
    NotAnIdentity { text: String },
    /// A label is blank.
    NotALabel { text: String },
    /// The parent is not an epic: only an epic may be a parent.
    ParentNotEpic { key: String },
    /// An epic was given a parent: an epic has none.
    EpicWithParent,
    /// An epic that has children was given another type: only an epic may be a parent.
    EpicWithChildren { key: String },
    /// `--set` names a field it does not set: one `nxs` writes itself, such as `key`, `createdBy`
    /// or `v1Id`, one another command writes, or none of the ticket's.
    NotSettable { field: String, hint: &'static str },
    /// One field is set twice in one update, under its name or an alias.
    SetTwice { field: &'static str },
    /// One update adds and removes the same key or label.
    AddedAndRemoved { text: String },
    /// A ticket was named as its own dependency, contribution or mention.
    SelfEdge { key: String },
    /// The update changes nothing.
    NothingToChange,
    /// A work link names no piece of work, or more than one: one of a PR, a branch or an
    /// artifact.
    NoWork,
    /// A work link's field does not belong to its kind, such as a state for a branch.
    NotForWork {
        field: &'static str,
        kind: &'static str,
    },
    /// A PR's state is none of `open`, `merged` and `closed`.
    NotAWorkState { text: String },
    /// A commit is not 4 to 64 hex digits.
    NotACommit { text: String },
    /// A URL or a branch name is blank or not one line.
    NotOneLine { field: &'static str, text: String },
    /// The note a reply names is not a note of the space: no object id, or none the local copy
    /// holds.
    NoteNotFound { note: String },
    /// The note a reply names is a note of another ticket.
    ReplyToOtherTicket { note: String, ticket: String },
    /// A resolution is none of `done`, `canceled` and `replaced`.
    NotAResolution { text: String },
    /// A ticket closed as done has no work link: a PR, a branch or an artifact.
    CloseNeedsWork { key: String },
    /// A ticket closed as replaced names no ticket that carries the work on.
    CloseNeedsReplacement { key: String },
    /// A replacement was named for a close that is not `replaced`.
    ReplacementWithoutReplaced,
    /// A ticket was named as its own replacement.
    ReplacedByItself { key: String },
    /// The ticket is closed already; reopen it first.
    AlreadyClosed { key: String },
    /// The ticket is closed, and a closed ticket is not claimed; reopen it first.
    Closed { key: String },
    /// The ticket is not closed, and only a closed ticket reopens.
    NotClosed { key: String },
    /// A status is none of `open`, `in_progress` and `closed`.
    NotAStatus { text: String },
    /// A sort is none of those the list or lane takes, which `sorts` names.
    NotASort { text: String, sorts: &'static str },
    /// A lane is none of `next`, `ready`, `blocked`, `deferred`, `closed`, `archived`, `recap`.
    NotALane { text: String },
    /// A page token without `paginate`, or `paginate` without a limit of at least 1.
    Paging { message: &'static str },
    /// The goal a `serves` reference names could not be resolved in the coordination space.
    Goal(GoalError),
    /// The ticket already has a `serves` reference to the goal.
    GoalAlreadyServed { key: String, goal: String },
    /// A reference's kind is none of those `nxs ticket ref` writes.
    NotAReferenceKind { text: String },
    /// A reference names a ticket of the referring ticket's own space, which is mentioned, not
    /// cited.
    CitesOwnSpace { target: String },
    /// The ticket has no reference of the kind to the target that a removal names.
    NoReference { key: String, target: String },
    /// A label was given with a removal, which writes none.
    LabelOnRemoval,
    /// The repository space is not open, or not held yet.
    NotHeld { space: SpaceId },
    /// The space is of a kind that holds no tickets, such as a coordination space.
    NotATicketSpace { space: SpaceId },
    /// A key could not be minted or resolved.
    Key(KeyError),
    /// The store refused the write: the collection does not belong in the space's kind.
    WrongSpace(WrongSpace),
    /// The store refused the write, or the database failed.
    Database { message: String },
}

impl fmt::Display for TicketError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TicketError::Missing { field } => write!(f, "the ticket's {field} is missing"),
            TicketError::TitleNotOneLine => f.write_str("the ticket's title must be one line"),
            TicketError::NotAType { text } => write!(
                f,
                "{text:?} is no ticket type; one of epic, bug, feature, chore, decision, question"
            ),
            TicketError::NotAPriority { text } => {
                write!(f, "{text:?} is no priority; one of P0 to P4, or 0 to 4")
            }
            TicketError::NotATime { field, text } => write!(
                f,
                "the {field} {text:?} is no RFC 3339 time, such as 2026-12-01 or 2026-12-01T09:00:00Z"
            ),
            TicketError::NotAnIdentity { text } => write!(
                f,
                "the assignee {text:?} is no identity; member:<member id> or account:<account fingerprint>"
            ),
            TicketError::NotALabel { text } => write!(f, "the label {text:?} is blank"),
            TicketError::ParentNotEpic { key } => write!(
                f,
                "{key} is no epic, and only an epic may be a parent"
            ),
            TicketError::EpicWithParent => {
                f.write_str("an epic has no parent: tickets have two levels, epics and the rest")
            }
            TicketError::EpicWithChildren { key } => write!(
                f,
                "the epic {key} has children, and only an epic may be a parent; move them first"
            ),
            TicketError::NotSettable { field, hint } => {
                write!(f, "--set does not set {field:?}: {hint}")
            }
            TicketError::SetTwice { field } => {
                write!(f, "the ticket's {field} is set twice in one update")
            }
            TicketError::AddedAndRemoved { text } => {
                write!(f, "{text} is both added and removed in one update")
            }
            TicketError::SelfEdge { key } => write!(
                f,
                "{key} cannot depend on, contribute to or mention itself"
            ),
            TicketError::NothingToChange => f.write_str(
                "the update changes nothing; give --set or a relation flag",
            ),
            TicketError::NoWork => f.write_str(
                "name one piece of work: a PR (with its branch, if any), a branch, or an artifact",
            ),
            TicketError::NotForWork { field, kind } => {
                write!(f, "a work link of the kind {kind} has no {field}")
            }
            TicketError::NotAWorkState { text } => {
                write!(f, "{text:?} is no PR state; one of open, merged, closed")
            }
            TicketError::NotACommit { text } => {
                write!(f, "the commit {text:?} is no commit; 4 to 64 hex digits")
            }
            TicketError::NotOneLine { field, text } => {
                write!(f, "the {field} {text:?} must be one line, and not blank")
            }
            TicketError::NoteNotFound { note } => {
                write!(f, "no note of this space has the id {note:?}")
            }
            TicketError::ReplyToOtherTicket { note, ticket } => write!(
                f,
                "the note {note} is on another ticket, and a note answers only a note of its own ticket {ticket}"
            ),
            TicketError::NotAResolution { text } => write!(
                f,
                "{text:?} is no resolution; one of done, canceled, replaced"
            ),
            TicketError::CloseNeedsWork { key } => write!(
                f,
                "{key} has no work link, and a ticket closes as done only with one; link a PR, a branch or an artifact with nxs ticket work, or close it --as canceled"
            ),
            TicketError::CloseNeedsReplacement { key } => write!(
                f,
                "{key} closes as replaced only with --replaced-by, the ticket that carries the work on"
            ),
            TicketError::ReplacementWithoutReplaced => f.write_str(
                "--replaced-by names the ticket that carries the work on, and goes only with --as replaced",
            ),
            TicketError::ReplacedByItself { key } => {
                write!(f, "{key} cannot be replaced by itself")
            }
            TicketError::AlreadyClosed { key } => write!(
                f,
                "{key} is closed already; reopen it with nxs ticket reopen first"
            ),
            TicketError::Closed { key } => write!(
                f,
                "{key} is closed, and a closed ticket is not claimed; reopen it with nxs ticket reopen first"
            ),
            TicketError::NotClosed { key } => {
                write!(f, "{key} is not closed, and only a closed ticket reopens")
            }
            TicketError::NotAStatus { text } => {
                write!(f, "{text:?} is no status; one of open, in_progress, closed")
            }
            TicketError::NotASort { text, sorts } => write!(f, "{text:?} is no sort; {sorts}"),
            TicketError::NotALane { text } => write!(
                f,
                "{text:?} is no lane; one of next, ready, blocked, deferred, closed, archived, recap"
            ),
            TicketError::Paging { message } => f.write_str(message),
            TicketError::Goal(e) => e.fmt(f),
            TicketError::GoalAlreadyServed { key, goal } => {
                write!(f, "{key} already serves the goal {goal}")
            }
            TicketError::NotAReferenceKind { text } => {
                write!(f, "{text:?} is no reference kind; cites or serves")
            }
            TicketError::CitesOwnSpace { target } => write!(
                f,
                "{target} is a ticket of this space, which is mentioned, not cited; use nxs ticket update --add-mention"
            ),
            TicketError::NoReference { key, target } => {
                write!(f, "{key} has no reference of that kind to {target}")
            }
            TicketError::LabelOnRemoval => {
                f.write_str("--label names a reference to add, and goes not with --remove")
            }
            TicketError::NotHeld { space } => write!(
                f,
                "this database does not hold the space {space} yet; sync it with nxs sync first"
            ),
            TicketError::NotATicketSpace { space } => write!(
                f,
                "the space {space} holds no tickets; tickets live in a repository space"
            ),
            TicketError::Key(e) => e.fmt(f),
            TicketError::WrongSpace(e) => e.fmt(f),
            TicketError::Database { message } => f.write_str(message),
        }
    }
}

impl std::error::Error for TicketError {}

impl From<GoalError> for TicketError {
    fn from(e: GoalError) -> Self {
        TicketError::Goal(e)
    }
}

impl From<KeyError> for TicketError {
    fn from(e: KeyError) -> Self {
        TicketError::Key(e)
    }
}

impl From<nocentraldb::Error> for TicketError {
    fn from(e: nocentraldb::Error) -> Self {
        TicketError::Database {
            message: e.to_string(),
        }
    }
}

impl From<MemberError> for TicketError {
    fn from(e: MemberError) -> Self {
        TicketError::Database {
            message: e.to_string(),
        }
    }
}

impl From<WriteError> for TicketError {
    fn from(e: WriteError) -> Self {
        match e {
            WriteError::WrongSpace(e) => TicketError::WrongSpace(e),
            e => TicketError::Database {
                message: e.to_string(),
            },
        }
    }
}
