//! Why a goal could not be added.

use std::fmt;

use crate::id::SpaceId;
use crate::members::MemberKind;
use crate::tickets::keys::KeyError;
use crate::write::WriteError;

/// Why a goal could not be added. A refusal writes nothing.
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
    /// The member is an agent or a sub-agent, and only a person puts a goal into focus or moves
    /// it in the order.
    GoalChangeNeedsAPerson { kind: MemberKind },
    /// No goal of the coordination space has the key or object id.
    GoalNotFound { goal: String },
    /// The goal to place a goal next to is not in focus.
    NotInFocus { goal: String },
    /// A key could not be minted, or one names two goals.
    Key(KeyError),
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
                "only a person puts a goal into focus or moves it, and this member is a {}; a goal it adds is proposed",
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
                "the goal {goal} is not in focus, so no goal goes next to it in the order"
            ),
            GoalError::Key(e) => e.fmt(f),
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
        GoalError::Database {
            message: e.to_string(),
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
