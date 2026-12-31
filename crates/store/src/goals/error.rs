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
    /// The database holds no repository space, where a goal without `--coordination` goes.
    NoRepositorySpace,
    /// A consumer was given for a goal of the repository space; only a coordination goal names
    /// one (RFC 0013, "Goals").
    ConsumerNeedsCoordination,
    /// No repository of the coordination space has the name given as the consumer.
    ConsumerNotFound { name: String },
    /// A contributor was given for a goal of the repository space; only a coordination goal has
    /// contributors (RFC 0013, "Goals").
    ContributorNeedsCoordination,
    /// The write would move a goal from the coordination to a repository (RFC 0013, "Moving a
    /// goal to the coordination"): `goal_move_is_one_way`.
    MoveIsOneWay(crate::goal_move_guard::OneWay),
    /// The goal moved already, to the coordination goal `to`.
    AlreadyMoved { goal: String, to: String },
    /// The goal moved to the coordination goal `to`, so its status no longer changes there.
    MovedGoalStays { goal: String, to: String },
    /// A rerun of a move that stopped names another consumer than the coordination goal the first
    /// run created serves.
    MoveConsumerDiffers {
        goal: String,
        to: String,
        serves: String,
        given: String,
    },
    /// `moved` was given as a status: only `nxs goal move` sets it.
    MovedByHand,
    /// The key names a goal in the repository space and one in the coordination space.
    AmbiguousGoal {
        goal: String,
        goals: Vec<super::FoundGoal>,
    },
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
            GoalError::NoRepositorySpace => f.write_str(
                "this database holds no repository space for the goal: run the command in a checkout of the repository, or add the goal to the coordination space with --coordination --consumer <repository>",
            ),
            GoalError::ConsumerNeedsCoordination => f.write_str(
                "only a goal of the coordination space names a consumer: add --coordination to add the goal there",
            ),
            GoalError::ConsumerNotFound { name } => write!(
                f,
                "no repository of the coordination space is named {name}: nxs repository list lists them"
            ),
            GoalError::AmbiguousGoal { goal, goals } => {
                let named: Vec<String> = goals
                    .iter()
                    .map(|g| format!("{} {:?} in the {} space (id {})", g.key, g.title, g.space.as_str(), g.id))
                    .collect();
                write!(
                    f,
                    "the key {goal} names {} goals: {}; name one by its id, or add --coordination for the coordination's",
                    goals.len(),
                    named.join(" and ")
                )
            }
            GoalError::ContributorNeedsCoordination => f.write_str(
                "only a goal of the coordination space has contributors: add --coordination to add the goal there, or move it with nxs goal move",
            ),
            GoalError::MoveIsOneWay(e) => e.fmt(f),
            GoalError::AlreadyMoved { goal, to } => {
                write!(f, "the goal {goal} moved already, to the coordination goal {to}")
            }
            GoalError::MovedGoalStays { goal, to } => write!(
                f,
                "the goal {goal} moved to the coordination goal {to}: change the status there"
            ),
            GoalError::MoveConsumerDiffers {
                goal,
                to,
                serves,
                given,
            } => write!(
                f,
                "a move of the goal {goal} stopped after it created the coordination goal {to}, which serves {serves}, not {given}: run nxs goal move {goal} --consumer {serves} to finish it, then change the consumer with nxs goal edit {to} --consumer {given}"
            ),
            GoalError::MovedByHand => f.write_str(
                "only nxs goal move sets a goal moved: it creates the goal in the coordination space",
            ),
            GoalError::Missing { field: "consumer" } => f.write_str(
                "a goal of the coordination space names its consumer: add --consumer <repository>, the repository it serves",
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
                write!(f, "no goal has the key or id {goal}")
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
            WriteError::GoalMoveIsOneWay(e) => GoalError::MoveIsOneWay(e),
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
