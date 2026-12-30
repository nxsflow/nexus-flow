//! Why a goal could not be added or changed.

use std::fmt;

use crate::id::SpaceId;
use crate::members::MemberKind;
use crate::space_kind::WrongSpace;
use crate::tickets::keys::KeyError;
use crate::write::WriteError;

/// Why a goal could not be added or changed. A refusal writes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoalError {
    /// `nexus-flow.toml` names no coordination space, so goals have nowhere to live.
    NoCoordinationSpace,
    /// The coordination space is named, but the database holds none of it yet.
    NotHeld { space: SpaceId },
    /// A required field is missing or blank.
    Missing { field: &'static str },
    /// The title holds a line break.
    TitleNotOneLine,
    /// The owner has neither the prefix `member:` nor `account:`, or nothing after it.
    NotAnIdentity { text: String },
    /// The member is an agent or a sub-agent, and only a person sets a status other than
    /// `proposed` or moves a goal in the order.
    GoalChangeNeedsAPerson { kind: MemberKind },
    /// No goal of the coordination space has the key or object id.
    GoalNotFound { goal: String },
    /// The goal to place a goal next to, or the goal to move, is not in focus.
    NotInFocus { goal: String },
    /// A place in the order was given for a status other than `focus`.
    PlaceNeedsFocus,
    /// A goal was to be placed before or after itself.
    PlaceNextToItself,
    /// An edit names no field to change and no place.
    NothingToChange,
    /// A target date that is not a calendar day as `YYYY-MM-DD` (RFC 0014, "A goal's target
    /// date").
    TargetDateInvalid { text: String },
    /// A key could not be minted, or one names two goals.
    Key(KeyError),
    /// The store refused the write: the collection does not belong in the space's kind.
    WrongSpace(WrongSpace),
    /// The store refused the write, or the database failed.
    Database { message: String },
}

impl fmt::Display for GoalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GoalError::NoCoordinationSpace => f.write_str(
                "nexus-flow.toml names no coordination space, where goals live: create one with nxs space create-coordination, or join one with nxs space join-coordination <space id>",
            ),
            GoalError::NotHeld { space } => write!(
                f,
                "this database holds none of the coordination space {space} yet: sync it with nxs sync, then run the command again"
            ),
            GoalError::Missing { field } => write!(f, "the goal's {field} is missing"),
            GoalError::TitleNotOneLine => f.write_str("the goal's title must be one line"),
            GoalError::NotAnIdentity { text } => write!(
                f,
                "the owner {text:?} is no identity; member:<member id> or account:<account fingerprint>"
            ),
            GoalError::GoalChangeNeedsAPerson { kind } => write!(
                f,
                "only a person sets a goal's status other than proposed, moves a goal in the order or changes the target date of a goal that is not proposed, and this member is a {}; a goal it adds is proposed",
                match kind {
                    MemberKind::SubAgent => "sub-agent",
                    MemberKind::Agent | MemberKind::Device => "agent",
                }
            ),
            GoalError::GoalNotFound { goal } => {
                write!(f, "no goal of the coordination space has the key or id {goal}")
            }
            GoalError::NotInFocus { goal } => write!(
                f,
                "the goal {goal} is not in focus, and only the goals in focus have a place in the order"
            ),
            GoalError::PlaceNeedsFocus => f.write_str(
                "only a goal that goes into focus takes a place in the order: --before and --after need the status focus",
            ),
            GoalError::PlaceNextToItself => {
                f.write_str("a goal does not go before or after itself")
            }
            GoalError::NothingToChange => f.write_str(
                "nothing to change: name a field to set, or a place with --first, --last, --before or --after",
            ),
            GoalError::TargetDateInvalid { text } => write!(
                f,
                "{text:?} is no target date: one is a calendar day as YYYY-MM-DD, such as 2027-01-03, or empty to clear it"
            ),
            GoalError::Key(e) => e.fmt(f),
            GoalError::WrongSpace(e) => e.fmt(f),
            GoalError::Database { message } => f.write_str(message),
        }
    }
}

impl std::error::Error for GoalError {}

impl From<KeyError> for GoalError {
    fn from(e: KeyError) -> Self {
        GoalError::Key(e)
    }
}

impl From<WriteError> for GoalError {
    fn from(e: WriteError) -> Self {
        match e {
            WriteError::WrongSpace(e) => GoalError::WrongSpace(e),
            e => GoalError::Database {
                message: e.to_string(),
            },
        }
    }
}

impl From<nocentraldb::Error> for GoalError {
    fn from(e: nocentraldb::Error) -> Self {
        GoalError::Database {
            message: e.to_string(),
        }
    }
}
