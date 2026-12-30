//! Moving a goal to the coordination, and a coordination goal's contributors (RFC 0013, "Goals",
//! "Moving a goal to the coordination").
//!
//! [`move_goal`] creates the goal in the coordination space with the repository goal's title,
//! description, `reachedWhen`, status and rank and `movedFrom`, then sets the repository goal
//! `moved` with `movedTo`. Tickets are left as they are: a reader follows `movedTo`. Each space
//! takes its own change, the coordination's first, so a repository goal never names a goal that
//! was not written. Any member that may add a goal may move one, agents included, since a move
//! does not change what is in focus. There is no move back: a coordination goal is refused with
//! `goal_move_is_one_way`, as the store's write path refuses the fields themselves
//! (`crate::goal_move_guard`).
//!
//! [`add_contributor`] adds a `goalsContributor` object; a contributor is never removed. pm and
//! people may add contributors; a role session may not.
//!
//! A move names its goal in the repository space first, and a contributor's goal in the
//! coordination space first, so a key both spaces hold names the goal the verb takes.

use nocentraldb::{Reference as Target, Value};

use super::add::{consumer, contributor, me, read};
use super::links::{self, CONTRIBUTORS};
use super::order;
use super::space::{self, Home};
use super::{Goal, GoalError, GoalScope, GoalSpace, GoalStatus};
use crate::coordination_keys::{self, GOALS};
use crate::goal_move_guard::OneWay;
use crate::members::MemberKind;
use crate::opened::Opened;
use crate::space_kind::SpaceKind;
use crate::tickets::time;

/// The fields a move copies from the repository goal.
const COPIED: [&str; 4] = ["title", "description", "reachedWhen", "rank"];

/// Moves the repository goal `goal` to the coordination space, serving the repository named
/// `consumer` with the repositories named `contributors`; returns the coordination goal.
pub async fn move_goal(
    opened: &Opened,
    goal: &str,
    consumer_name: Option<&str>,
    contributors: &[String],
) -> Result<Goal, GoalError> {
    let (from, id) = first_in(opened, goal, GoalScope::Repository).await?;
    if from.kind == GoalSpace::Coordination {
        return Err(GoalError::MoveIsOneWay(OneWay {
            field: "movedTo",
            space: SpaceKind::Coordination,
        }));
    }
    let object = opened
        .get(&from.id, GOALS, id)
        .await?
        .ok_or_else(|| GoalError::GoalNotFound {
            goal: goal.to_owned(),
        })?;
    let status = object
        .get::<&str>("status")?
        .and_then(|s| s.parse().ok())
        .unwrap_or(GoalStatus::Later);
    if status == GoalStatus::Moved {
        let to = read(opened, &from, id, &[]).await?.moved_to;
        return Err(GoalError::AlreadyMoved {
            goal: goal.to_owned(),
            to: to.map(|t| t.key.unwrap_or(t.id)).unwrap_or_default(),
        });
    }
    let name = consumer_name.ok_or(GoalError::Missing { field: "consumer" })?;
    let to = space::home(opened, GoalSpace::Coordination)?;
    let consumer = consumer(opened, &to, name).await?;
    let repositories = repositories(opened, &to, contributors).await?;
    let (me, _) = me(to.space).await?;
    let me = me.to_string();
    let (repository_me, _) = me_in(&from).await?;
    let key = coordination_keys::mint(opened, &to.id).await?.to_string();
    let now = time::now();
    let mut values = vec![
        ("key", Value::from(key.as_str())),
        ("status", Value::from(status.as_str())),
        ("statusAt", Value::from(now.as_str())),
        ("statusBy", Value::from(me.as_str())),
        ("createdAt", Value::from(now.as_str())),
        ("createdBy", Value::from(me.as_str())),
        ("consumer", Value::from(consumer)),
        ("movedFrom", Value::from(Target::new(from.id.0, id))),
    ];
    for field in COPIED {
        if let Some(text) = object.get::<&str>(field)? {
            values.push((field, Value::from(text)));
        }
    }
    let mut created = None;
    opened
        .write(&to.id, |w| {
            let goal = w.create(GOALS, values)?;
            for repository in &repositories {
                w.create(CONTRIBUTORS, contributor(goal, *repository, &me, &now))?;
            }
            created = Some(goal);
            Ok(())
        })
        .await?;
    let moved = created.expect("the goal is created in the change");
    let has_rank = object.get::<&str>("rank")?.is_some();
    opened
        .write(&from.id, |w| {
            let mut values = vec![
                ("status", Value::from(GoalStatus::Moved.as_str())),
                ("statusAt", Value::from(now.as_str())),
                ("statusBy", Value::from(repository_me.as_str())),
                ("movedTo", Value::from(Target::new(to.id.0, moved))),
            ];
            if has_rank {
                values.push(("rank", Value::clear()));
            }
            w.update(GOALS, id, values)
        })
        .await?;
    let in_focus = order::in_focus(opened, &to.id).await?;
    read(opened, &to, moved, &in_focus).await
}

/// Adds the repository named `repository` to the contributors of the coordination goal `goal`,
/// unless it is one already; returns the goal.
pub async fn add_contributor(
    opened: &Opened,
    goal: &str,
    repository: &str,
) -> Result<Goal, GoalError> {
    let (home, id) = first_in(opened, goal, GoalScope::Coordination).await?;
    if home.kind != GoalSpace::Coordination {
        return Err(GoalError::ContributorNeedsCoordination);
    }
    let (me, kind) = me(home.space).await?;
    if kind == MemberKind::SubAgent {
        return Err(GoalError::GoalChangeNeedsAPerson { kind });
    }
    let record = consumer(opened, &home, repository).await?;
    if !links::contributors(opened, &home.id, id)
        .await?
        .contains(&record)
    {
        let (me, now) = (me.to_string(), time::now());
        opened
            .write(&home.id, |w| {
                w.create(CONTRIBUTORS, contributor(id, record, &me, &now))
                    .map(drop)
            })
            .await?;
    }
    let in_focus = order::in_focus(opened, &home.id).await?;
    read(opened, &home, id, &in_focus).await
}

/// The goal `goal` names in the spaces `scope` allows, or else in any space that holds goals: a
/// key both spaces hold names the goal a verb takes, and a goal only the other space holds gives
/// the verb's own refusal rather than `goal_not_found`.
async fn first_in<'o>(
    opened: &'o Opened,
    goal: &str,
    scope: GoalScope,
) -> Result<(Home<'o>, nocentraldb::ObjectId), GoalError> {
    match space::locate(opened, goal, scope).await {
        Err(GoalError::GoalNotFound { .. } | GoalError::NoRepositorySpace) => {
            space::locate(opened, goal, GoalScope::Any).await
        }
        found => found,
    }
}

/// The `requestsRepository` records of the coordination space `home` named `names`, each once.
async fn repositories(
    opened: &Opened,
    home: &Home<'_>,
    names: &[String],
) -> Result<Vec<nocentraldb::ObjectId>, GoalError> {
    let mut records = Vec::new();
    for name in names {
        let record = consumer(opened, home, name).await?;
        if !records.contains(&record) {
            records.push(record);
        }
    }
    Ok(records)
}

/// This database's member id in the space `home`, as text.
async fn me_in(home: &Home<'_>) -> Result<(String, MemberKind), GoalError> {
    let (id, kind) = me(home.space).await?;
    Ok((id.to_string(), kind))
}
