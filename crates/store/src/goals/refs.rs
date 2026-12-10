//! Goals as the targets of a ticket's references (RFC 0005, "A ticket serves a goal"):
//! [`target`] resolves a goal's key or object id in the coordination space `nexus-flow.toml`
//! names, with the label a `serves` reference is written with; [`current`] names that space, so
//! a reader tells a goal of the current coordination space from one of another; [`in_focus`]
//! reads the goals in focus in their order, which focus ranks by (RFC 0005, "Ranking").

use nocentraldb::{Object, Reference as Target};

use super::add::{coordination, goal_of};
use super::order::{self, goal_id};
use super::GoalError;
use crate::coordination_keys::GOALS;
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::space_kind::SpaceKind;

/// The goal `text` names, by key or object id, in the coordination space of `opened`, and its
/// key and title, the label a reference to it is written with.
pub(crate) async fn target(opened: &Opened, text: &str) -> Result<(Target, String), GoalError> {
    let (space, _) = coordination(opened)?;
    let id = goal_id(opened, &space, text).await?;
    let object = opened
        .get(&space, GOALS, id)
        .await?
        .filter(|object| !object.deleted())
        .ok_or_else(|| GoalError::GoalNotFound {
            goal: text.to_owned(),
        })?;
    let goal = goal_of(&object)?;
    Ok((
        Target::new(space.0, id),
        format!("{} {}", goal.key, goal.title),
    ))
}

/// The coordination space `nexus-flow.toml` names, held or not; `None` when it names none.
pub(crate) fn current(opened: &Opened) -> Option<SpaceId> {
    opened
        .spaces()
        .iter()
        .map(|(id, _)| *id)
        .find(|id| opened.kind(id) == Some(SpaceKind::Coordination))
}

/// The status of the goal `object`, as it is stored and printed; a goal stored without one reads
/// as `later`.
pub(crate) fn status(object: &Object) -> Result<String, GoalError> {
    Ok(goal_of(object)?.status.as_str().to_owned())
}

/// A goal in focus, as a ticket that ranks by it names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Focused {
    /// The goal, as a reference into the coordination space names it.
    pub target: Target,
    pub key: String,
    pub title: String,
}

/// The goals in focus of the coordination space `nexus-flow.toml` names, in their order; `None`
/// for a reader that holds no copy of it, or when the file names none.
pub(crate) async fn in_focus(opened: &Opened) -> Result<Option<Vec<Focused>>, GoalError> {
    let space = match coordination(opened) {
        Ok((space, _)) => space,
        Err(GoalError::NoCoordinationSpace | GoalError::NotHeld { .. }) => return Ok(None),
        Err(e) => return Err(e),
    };
    let goals = order::in_focus(opened, &space).await?;
    Ok(Some(
        goals
            .into_iter()
            .map(|goal| Focused {
                target: Target::new(space.0, goal.id),
                key: goal.key,
                title: goal.title,
            })
            .collect(),
    ))
}

/// The goal `text` names, by key or object id, in the coordination space of `opened`, as a
/// reference into that space.
pub(crate) async fn named(opened: &Opened, text: &str) -> Result<Target, GoalError> {
    Ok(target(opened, text).await?.0)
}

/// Refuses a reader that holds no copy of the coordination space `nexus-flow.toml` names.
pub(crate) fn held(opened: &Opened) -> Result<(), GoalError> {
    coordination(opened).map(drop)
}
