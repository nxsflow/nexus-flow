//! The goals (RFC 0013, "The browser package", "Goals"): `goals(spaceId)` and `goal(spaceId, key)`,
//! from the local copy, in the RFC's TypeScript shape, members by tag and role. The goals of a
//! repository space or a coordination space are that space's own, as `nxs goal list --all`
//! orders them: the goals in focus in their order, then the others by status and when it was
//! set. A coordination goal names its `consumer` and its `contributors`; a moved goal names the
//! coordination goal it became in `movedTo`, and that goal the repository goal it came from in
//! `movedFrom` (NXS-640). Each goal carries RFC 0014's
//! `targetDate` (NXS-651).

use nexus_flow_facade::{
    Engine, Error, Goal as Stored, GoalError, GoalFilter, GoalScope, Member, SpaceId, SpaceKind,
};
use serde::Serialize;

use crate::{author, failure, member, Failure, MovedFrom, Person};

/// A goal as `goals` lists it and `goal` reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    pub key: String,
    pub title: String,
    pub description: Option<String>,
    pub reached_when: Option<String>,
    /// The date it is to be reached by, `YYYY-MM-DD`; `None` for none (RFC 0014, NXS-651).
    pub target_date: Option<String>,
    /// `proposed`, `focus`, `later`, `reached`, `dropped` or `moved`.
    pub status: &'static str,
    /// Its place among the goals in focus, 1 first; `None` out of focus.
    pub position: Option<u32>,
    pub status_at: Option<String>,
    pub status_by: Option<Person>,
    pub status_comment: Option<String>,
    pub owner: Option<Person>,
    /// In a coordination space, the repository it serves, by name; `None` in a repository space,
    /// and for a coordination goal added before goals named one.
    pub consumer: Option<String>,
    /// In a coordination space, the contributing repositories by name, in the order they were
    /// added.
    pub contributors: Vec<String>,
    /// Where a moved goal went; `None` unless it moved.
    pub moved_to: Option<MovedTo>,
    /// Where it came from; `None` unless it moved here.
    pub moved_from: Option<MovedFrom>,
    pub conflict: bool,
}

/// Where a moved goal went: the coordination goal's key and title, `None` both where the database
/// does not hold it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MovedTo {
    pub key: Option<String>,
    pub title: Option<String>,
}

/// What `goals(spaceId)` answers: the goals of the space, in focus first; empty for a space that
/// holds none.
pub async fn goals(engine: &mut Engine, space: SpaceId) -> Result<Vec<Goal>, Failure> {
    let Some(scope) = scope(engine, space).await? else {
        return Ok(Vec::new());
    };
    let all = GoalFilter {
        all: true,
        scope,
        ..GoalFilter::default()
    };
    let Some(listed) = held(engine.goals(&all).await)? else {
        return Ok(Vec::new());
    };
    let members = engine.members().await.map_err(|e| failure(&e))?;
    Ok(listed.into_iter().map(|g| goal_of(g, &members)).collect())
}

/// What `goal(spaceId, key)` answers: the goal `key`, by key or object id; `None` when the space
/// holds no such goal.
pub async fn goal(engine: &mut Engine, space: SpaceId, key: &str) -> Result<Option<Goal>, Failure> {
    let Some(scope) = scope(engine, space).await? else {
        return Ok(None);
    };
    let Some(detail) = held(engine.goal_in(key, scope).await)? else {
        return Ok(None);
    };
    let members = engine.members().await.map_err(|e| failure(&e))?;
    Ok(Some(goal_of(detail.goal, &members)))
}

/// The goals `space` holds, when it is a repository or coordination space the database holds:
/// the engine reads from it then, and only its own goals are read.
async fn scope(engine: &mut Engine, space: SpaceId) -> Result<Option<GoalScope>, Failure> {
    let listed = engine.listed_spaces().await.map_err(|e| failure(&e))?;
    let kind = listed
        .iter()
        .find(|l| l.space == space)
        .and_then(|l| l.kind);
    let scope = goal_scope(kind);
    if scope.is_some() {
        engine.read_space(space).await.map_err(|e| failure(&e))?;
    }
    Ok(scope)
}

/// The goals a space of `kind` holds: its own, for a repository or coordination space.
pub(crate) fn goal_scope(kind: Option<SpaceKind>) -> Option<GoalScope> {
    match kind {
        Some(SpaceKind::Repository) => Some(GoalScope::Repository),
        Some(SpaceKind::Coordination) => Some(GoalScope::Coordination),
        _ => None,
    }
}

fn held<T>(read: Result<T, Error>) -> Result<Option<T>, Failure> {
    match read {
        Ok(value) => Ok(Some(value)),
        Err(Error::Goal(
            GoalError::NoCoordinationSpace
            | GoalError::NoRepositorySpace
            | GoalError::NotHeld { .. }
            | GoalError::GoalNotFound { .. },
        )) => Ok(None),
        Err(e) => Err(failure(&e)),
    }
}

fn goal_of(g: Stored, members: &[Member]) -> Goal {
    Goal {
        key: g.key,
        title: g.title,
        description: g.description,
        reached_when: g.reached_when,
        target_date: g.target_date,
        status: g.status.as_str(),
        position: g.position,
        status_at: g.status_at,
        status_by: g.status_by.map(|by| member(&by, members)),
        status_comment: g.status_comment,
        owner: g.owner.map(|owner| author(&owner, members)),
        consumer: g.consumer,
        contributors: g.contributors,
        moved_to: g.moved_to.map(|to| MovedTo {
            key: to.key,
            title: to.title,
        }),
        moved_from: g.moved_from.map(|from| MovedFrom {
            repository: from.repository,
            key: from.key,
        }),
        conflict: g.conflict.unwrap_or(false),
    }
}
