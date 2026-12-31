//! Goals as the targets of a ticket's references (RFC 0005, "A ticket serves a goal"; RFC 0013,
//! "Goals"): [`target`] resolves a goal's key or object id in the repository space or the
//! coordination space `nexus-flow.toml` names, with the label a `serves` reference is written
//! with; [`current`] names those spaces, so a reader tells a goal of its own spaces from one of
//! another; [`in_focus`] reads the goals in focus in their order, the repository's first, which
//! focus ranks by (RFC 0005, "Ranking").

use nocentraldb::{Object, Reference as Target};

use super::add::goal_of;
use super::space::{self, GoalScope, GoalSpace};
use super::{order, GoalError};
use crate::coordination_keys::GOALS;
use crate::id::SpaceId;
use crate::opened::Opened;

/// The goal `text` names, by key or object id, in the spaces of `opened` that hold goals, and
/// its key and title, the label a reference to it is written with.
pub(crate) async fn target(opened: &Opened, text: &str) -> Result<(Target, String), GoalError> {
    let (home, id) = space::locate(opened, text, GoalScope::Any).await?;
    let space = home.id;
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

/// The spaces goals of `opened` live in, held or not: its repository space and the coordination
/// space `nexus-flow.toml` names.
pub(crate) fn current(opened: &Opened) -> Vec<SpaceId> {
    space::current(opened)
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
    /// The repository goal it came from, when a move created it: the tickets that served that
    /// goal serve it (RFC 0013, "Moving a goal to the coordination").
    pub came_from: Option<Target>,
    pub key: String,
    pub title: String,
}

/// The goals in focus of the spaces of `opened` that hold goals, the repository's in their order,
/// then the coordination's in theirs (RFC 0013, "Goals"). `None`, focus not known, for a reader
/// that holds no copy of the coordination space while its repository space has no goal in focus,
/// as before repository goals (RFC 0005, "Ranking").
pub(crate) async fn in_focus(opened: &Opened) -> Result<Option<Vec<Focused>>, GoalError> {
    let homes = space::homes(opened, GoalScope::Any);
    let mut focused = Vec::new();
    for home in &homes {
        for goal in order::in_focus(opened, &home.id).await? {
            let target = Target::new(home.id.0, goal.id);
            focused.push(Focused {
                target,
                came_from: came_from(opened, target).await?,
                key: goal.key,
                title: goal.title,
            });
        }
    }
    let coordination = homes.iter().any(|h| h.kind == GoalSpace::Coordination);
    if !coordination && focused.is_empty() {
        return Ok(None);
    }
    Ok(Some(focused))
}

/// The goal `text` names, by key or object id, in the spaces of `opened` that hold goals, as a
/// reference into its space.
pub(crate) async fn named(opened: &Opened, text: &str) -> Result<Target, GoalError> {
    Ok(target(opened, text).await?.0)
}

/// The repository goal the goal `target` came from, when a move created it.
pub(crate) async fn came_from(
    opened: &Opened,
    target: Target,
) -> Result<Option<Target>, GoalError> {
    super::links::came_from(opened, target).await
}

/// Refuses a reader that holds no copy of the coordination space: one whose focus is not known
/// ([`in_focus`]).
pub(crate) fn held(opened: &Opened) -> Result<(), GoalError> {
    super::add::coordination(opened).map(drop)
}
