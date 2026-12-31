//! What links a goal to others (RFC 0013, "Goals", "Moving a goal to the coordination"): a
//! coordination goal's contributors, `goalsContributor` objects read through `byGoal`, and the
//! references a move writes, `movedTo` on the repository goal and `movedFrom` on the coordination
//! goal. A reader resolves each where its database holds the other space, and names the
//! repository a goal came from by the coordination's record for that repository space.

use std::collections::HashMap;

use nocentraldb::{Object, ObjectId, Reference as Target, Value};

use super::space::Home;
use super::{Goal, GoalError, GoalSpace, MovedFrom, MovedTo};
use crate::coordination_keys::GOALS;
use crate::id::SpaceId;
use crate::opened::Opened;

/// The contributors' collection.
pub(crate) const CONTRIBUTORS: &str = "goalsContributor";

/// The index of a goal's contributors, in the order they were added.
const BY_GOAL: &str = "byGoal";

/// Fills in `goal`, read from `object` of the space `home`, its contributors, by the names
/// `consumers` gives their records, and where it moved to or came from.
pub(super) async fn fill(
    opened: &Opened,
    home: &Home<'_>,
    object: &Object,
    goal: &mut Goal,
    consumers: &HashMap<ObjectId, String>,
) -> Result<(), GoalError> {
    if home.kind == GoalSpace::Coordination {
        let mut names = Vec::new();
        for repository in contributors(opened, &home.id, object.id()).await? {
            if let Some(name) = consumers.get(&repository) {
                if !names.contains(name) {
                    names.push(name.clone());
                }
            }
        }
        goal.contributors = names;
    }
    if let Some(to) = object.get::<Target>("movedTo")? {
        let held = held_goal(opened, to).await;
        goal.moved_to = Some(MovedTo {
            space: SpaceId(to.space).to_string(),
            id: to.id.to_string(),
            key: held.as_ref().map(|(key, _)| key.clone()),
            title: held.map(|(_, title)| title),
        });
    }
    if let Some(from) = object.get::<Target>("movedFrom")? {
        let space = SpaceId(from.space).to_string();
        let repository = crate::requests::repositories::all(opened, &home.id)
            .await
            .ok()
            .and_then(|records| {
                records
                    .into_iter()
                    .find(|r| r.repository.space == space)
                    .map(|r| r.repository.name)
            });
        goal.moved_from = Some(MovedFrom {
            space,
            id: from.id.to_string(),
            repository,
            key: held_goal(opened, from).await.map(|(key, _)| key),
        });
    }
    Ok(())
}

/// The `requestsRepository` records the contributors of the goal `goal` of the space `space`
/// name, in the order they were added.
pub(super) async fn contributors(
    opened: &Opened,
    space: &SpaceId,
    goal: ObjectId,
) -> Result<Vec<ObjectId>, GoalError> {
    let mut repositories = Vec::new();
    for object in opened
        .find(space, CONTRIBUTORS, BY_GOAL, vec![Value::from(goal)])
        .await?
    {
        if object.deleted() {
            continue;
        }
        if let Some(repository) = object.get::<ObjectId>("repository")? {
            repositories.push(repository);
        }
    }
    Ok(repositories)
}

/// The goal of the coordination space `space` whose `movedFrom` is `from`: what a move of `from`
/// created, when it stopped before it set the repository goal `moved`.
pub(super) async fn moved_here(
    opened: &Opened,
    space: &SpaceId,
    from: Target,
) -> Result<Option<Object>, GoalError> {
    for status in super::GoalStatus::ALL {
        let found = opened
            .find(
                space,
                GOALS,
                super::order::BY_STATUS,
                vec![Value::from(status.as_str())],
            )
            .await?;
        for object in found {
            if !object.deleted() && object.get::<Target>("movedFrom")? == Some(from) {
                return Ok(Some(object));
            }
        }
    }
    Ok(None)
}

/// The key and title of the goal `target`, where the database holds its space.
async fn held_goal(opened: &Opened, target: Target) -> Option<(String, String)> {
    let object = opened
        .get(&SpaceId(target.space), GOALS, target.id)
        .await
        .ok()??;
    let text = |field| {
        object
            .get::<&str>(field)
            .ok()
            .flatten()
            .unwrap_or_default()
            .to_owned()
    };
    Some((text("key"), text("title")))
}

/// The repository goal the goal `target` came from, when a move created it: the tickets that
/// served that goal serve this one, since a reader follows `movedTo` (RFC 0013).
pub(crate) async fn came_from(
    opened: &Opened,
    target: Target,
) -> Result<Option<Target>, GoalError> {
    let Ok(Some(object)) = opened.get(&SpaceId(target.space), GOALS, target.id).await else {
        return Ok(None);
    };
    Ok(object.get::<Target>("movedFrom")?)
}
