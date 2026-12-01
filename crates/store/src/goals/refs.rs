//! Goals as the targets of a ticket's references (RFC 0005, "A ticket serves a goal"):
//! [`target`] resolves a goal's key or object id in the coordination space `nexus-flow.toml`
//! names, with the label a `serves` reference is written with; [`current`] names that space, so
//! a reader tells a goal of the current coordination space from one of another.

use nocentraldb::{Object, Reference as Target};

use super::add::{coordination, goal_of};
use super::order::goal_id;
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
