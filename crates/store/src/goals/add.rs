//! Adding a goal (RFC 0005, "The goal", "Status"; RFC 0013, "Goals"): `add` checks the goal,
//! finds the space it goes into, the repository space or, with `coordination`, the coordination
//! space `nexus-flow.toml` names, mints the goal's key there and writes the goal through the
//! store's one write path, as one change of that space. In the repository space the key shares
//! one numbering per tag with the space's tickets. A coordination goal names its consumer, the
//! `requestsRepository` record of the repository it serves. `createdBy` and `statusBy` are the
//! member the database runs as, and `createdAt` and `statusAt` the same instant.
//!
//! **Who adds what.** The member's kind comes from its certificate in the goal's space. A
//! goal an agent or a sub-agent adds is `proposed`, and one it asks to put into focus is refused
//! with `goal_change_needs_a_person` before anything is minted or written. A person's device adds
//! a goal `later`, or `focus` with its place in the order, the rank written with it.

use std::collections::HashMap;

use nocentraldb::{MemberId, Object, ObjectId, Space, Value};

use super::links::{self, CONTRIBUTORS};
use super::order::{self, InFocus};
use super::read::{count, serving};
use super::space::{self, Home};
use super::{Goal, GoalError, GoalSpace, GoalStatus, NewGoal};
use crate::coordination_keys::{self, GOALS};
use crate::id::SpaceId;
use crate::members::{self, MemberKind};
use crate::opened::Opened;
use crate::space_kind::SpaceKind;
use crate::tickets::check::is_identity;
use crate::tickets::time;

/// Checks `new` and writes it into its space of `opened`, as one change, with a key minted for it
/// there; returns it with its place in the order.
pub async fn add(opened: &Opened, new: NewGoal) -> Result<Goal, GoalError> {
    check(&new)?;
    let home = space::home(
        opened,
        if new.coordination {
            GoalSpace::Coordination
        } else {
            GoalSpace::Repository
        },
    )?;
    let consumer = match (home.kind, new.consumer.as_deref()) {
        (GoalSpace::Coordination, None) => return Err(GoalError::Missing { field: "consumer" }),
        (GoalSpace::Coordination, Some(name)) => Some(consumer(opened, &home, name).await?),
        (GoalSpace::Repository, Some(_)) => return Err(GoalError::ConsumerNeedsCoordination),
        (GoalSpace::Repository, None) => None,
    };
    if home.kind == GoalSpace::Repository && !new.contributors.is_empty() {
        return Err(GoalError::ContributorNeedsCoordination);
    }
    let mut contributors = Vec::new();
    for name in &new.contributors {
        let id = self::consumer(opened, &home, name).await?;
        if !contributors.contains(&id) {
            contributors.push(id);
        }
    }
    let space_id = home.id;
    let (me, kind) = me(home.space).await?;
    let status = match (&new.focus, kind) {
        (Some(_), MemberKind::Agent | MemberKind::SubAgent) => {
            return Err(GoalError::GoalChangeNeedsAPerson { kind })
        }
        (None, MemberKind::Agent | MemberKind::SubAgent) => GoalStatus::Proposed,
        (None, MemberKind::Device) => GoalStatus::Later,
        (Some(_), MemberKind::Device) => GoalStatus::Focus,
    };
    let rank = match &new.focus {
        Some(place) => {
            let in_focus = order::in_focus(opened, &space_id).await?;
            Some(order::rank_at(opened, &space_id, &in_focus, place).await?)
        }
        None => None,
    };
    let key = match home.kind {
        GoalSpace::Repository => crate::tickets::keys::mint(opened, &space_id).await?,
        GoalSpace::Coordination => coordination_keys::mint(opened, &space_id).await?,
    }
    .to_string();
    let me = me.to_string();
    let now = time::now();
    let mut created = None;
    opened
        .write(&space_id, |w| {
            let mut values = vec![
                ("key", Value::from(key.as_str())),
                ("title", Value::from(new.title.as_str())),
                ("status", Value::from(status.as_str())),
                ("statusAt", Value::from(now.as_str())),
                ("createdAt", Value::from(now.as_str())),
                ("createdBy", Value::from(me.as_str())),
                ("statusBy", Value::from(me.as_str())),
            ];
            let optional = [
                ("description", &new.description),
                ("reachedWhen", &new.reached_when),
                ("owner", &new.owner),
                ("rank", &rank),
                ("targetDate", &new.target_date),
            ];
            for (field, value) in optional {
                if let Some(value) = value.as_deref().filter(|v| !v.trim().is_empty()) {
                    values.push((field, Value::from(value)));
                }
            }
            if let Some(consumer) = consumer {
                values.push(("consumer", Value::from(consumer)));
            }
            let goal = w.create(GOALS, values)?;
            for repository in &contributors {
                w.create(CONTRIBUTORS, contributor(goal, *repository, &me, &now))?;
            }
            created = Some(goal);
            Ok(())
        })
        .await?;
    let id = created.expect("the goal is created in the change");
    let in_focus = order::in_focus(opened, &space_id).await?;
    read(opened, &home, id, &in_focus).await
}

/// The fields of a `goalsContributor` object: `repository` contributes to `goal`, added by `me`
/// at `now`.
pub(super) fn contributor(
    goal: ObjectId,
    repository: ObjectId,
    me: &str,
    now: &str,
) -> Vec<(&'static str, Value)> {
    vec![
        ("goal", Value::from(goal)),
        ("repository", Value::from(repository)),
        ("addedAt", Value::from(now)),
        ("addedBy", Value::from(me)),
    ]
}

/// The object id of the `requestsRepository` record of the coordination space `home` named
/// `name`, the goal's consumer: of the records with that name, one that has not left first.
pub(super) async fn consumer(
    opened: &Opened,
    home: &Home<'_>,
    name: &str,
) -> Result<ObjectId, GoalError> {
    let records = crate::requests::repositories::all(opened, &home.id)
        .await
        .map_err(|e| GoalError::Database {
            message: e.to_string(),
        })?;
    let mut named: Vec<_> = records
        .into_iter()
        .filter(|r| r.repository.name == name)
        .collect();
    named.sort_by_key(|r| r.repository.left);
    named
        .first()
        .map(|r| r.id)
        .ok_or_else(|| GoalError::ConsumerNotFound {
            name: name.to_owned(),
        })
}

/// The names of the `requestsRepository` records of the space `home`, by object id: what a
/// goal's consumer is printed as. Empty for a repository space.
pub(super) async fn consumers(
    opened: &Opened,
    home: &Home<'_>,
) -> Result<HashMap<ObjectId, String>, GoalError> {
    if home.kind != GoalSpace::Coordination {
        return Ok(HashMap::new());
    }
    let records = crate::requests::repositories::all(opened, &home.id)
        .await
        .map_err(|e| GoalError::Database {
            message: e.to_string(),
        })?;
    Ok(records
        .into_iter()
        .map(|r| (r.id, r.repository.name))
        .collect())
}

/// The title is one line and not blank, and the owner, when given, is an identity.
fn check(new: &NewGoal) -> Result<(), GoalError> {
    check_title(&new.title)?;
    super::status::check_target_date(new.target_date.as_deref())?;
    check_owner(new.owner.as_deref())
}

/// The title is one line and not blank.
pub(super) fn check_title(title: &str) -> Result<(), GoalError> {
    if title.trim().is_empty() {
        return Err(GoalError::Missing { field: "title" });
    }
    if title.contains(['\n', '\r']) {
        return Err(GoalError::TitleNotOneLine);
    }
    Ok(())
}

/// The owner, when given, is an identity.
pub(super) fn check_owner(owner: Option<&str>) -> Result<(), GoalError> {
    match owner.filter(|owner| !is_identity(owner)) {
        Some(text) => Err(GoalError::NotAnIdentity {
            text: text.to_owned(),
        }),
        None => Ok(()),
    }
}

/// The coordination space `nexus-flow.toml` names, which must be held.
pub(super) fn coordination(opened: &Opened) -> Result<(SpaceId, &Space), GoalError> {
    let (id, space) = opened
        .spaces()
        .iter()
        .find(|(id, _)| opened.kind(id) == Some(SpaceKind::Coordination))
        .ok_or(GoalError::NoCoordinationSpace)?;
    match space {
        Some(space) => Ok((*id, space)),
        None => Err(GoalError::NotHeld { space: *id }),
    }
}

/// The member the database runs as in `space`, the goal's space, and its kind from its
/// certificate.
pub(super) async fn me(space: &Space) -> Result<(MemberId, MemberKind), GoalError> {
    space
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.is_self)
        .map(|m| (m.id, members::kind(m.kind)))
        .ok_or_else(|| GoalError::Database {
            message: "this database's member is not a member of the goal's space".to_owned(),
        })
}

/// The goal `id` of the space `home`, with its space, its consumer, its place among `in_focus`
/// and the number of this repository's tickets that serve it.
pub(super) async fn read(
    opened: &Opened,
    home: &Home<'_>,
    id: ObjectId,
    in_focus: &[InFocus],
) -> Result<Goal, GoalError> {
    let space = &home.id;
    let object = opened
        .get(space, GOALS, id)
        .await?
        .ok_or_else(|| GoalError::GoalNotFound {
            goal: id.to_string(),
        })?;
    let mut goal = goal_in(opened, &object, home, &consumers(opened, home).await?).await?;
    goal.position = order::position(in_focus, id);
    if repository_held(opened) {
        let target = nocentraldb::Reference::new(space.0, id);
        goal.tickets = Some(count(serving(opened, target).await?.len()));
    }
    Ok(goal)
}

/// Whether the database holds a repository space, whose tickets may serve a goal.
pub(super) fn repository_held(opened: &Opened) -> bool {
    opened
        .spaces()
        .iter()
        .any(|(id, space)| space.is_some() && opened.kind(id) == Some(SpaceKind::Repository))
}

/// A goal of the space `home` as its object holds it, its consumer and contributors named by
/// `consumers`, and where it moved to or came from.
pub(super) async fn goal_in(
    opened: &Opened,
    object: &Object,
    home: &Home<'_>,
    consumers: &HashMap<ObjectId, String>,
) -> Result<Goal, GoalError> {
    let mut goal = goal_of(object)?;
    goal.space = home.kind;
    goal.consumer = object
        .get::<ObjectId>("consumer")?
        .and_then(|id| consumers.get(&id).cloned());
    links::fill(opened, home, object, &mut goal, consumers).await?;
    Ok(goal)
}

/// A goal as its object holds it, without its space or consumer; a goal without a status reads
/// as `later`.
pub(super) fn goal_of(object: &Object) -> Result<Goal, GoalError> {
    let text = |field: &str| -> Result<Option<String>, GoalError> {
        Ok(object.get::<&str>(field)?.map(str::to_owned))
    };
    let status = text("status")?
        .and_then(|s| s.parse().ok())
        .unwrap_or(GoalStatus::Later);
    Ok(Goal {
        id: object.id().to_string(),
        key: text("key")?.unwrap_or_default(),
        title: text("title")?.unwrap_or_default(),
        description: text("description")?,
        reached_when: text("reachedWhen")?,
        status,
        position: None,
        status_at: text("statusAt")?,
        status_comment: text("statusComment")?,
        status_by: text("statusBy")?,
        owner: text("owner")?,
        created_at: text("createdAt")?,
        created_by: text("createdBy")?,
        conflict: None,
        tickets: None,
        target_date: text("targetDate")?,
        space: GoalSpace::Repository,
        consumer: None,
        contributors: Vec::new(),
        moved_to: None,
        moved_from: None,
    })
}
