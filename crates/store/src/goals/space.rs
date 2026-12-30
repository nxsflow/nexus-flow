//! Where goals live (RFC 0013, "Goals"): a repository's goals in its repository space, a group's
//! in the coordination space. This module is the one place that names the spaces goals are read
//! from and their order: [`homes`] gives the repository space first, then the coordination
//! space, and every list, `nxs prime` and a ticket's focus follow it. [`home`] gives the space a
//! new goal goes into, and [`locate`] the goal a key or an object id names across them.
//!
//! **A key in two spaces.** A member mints its goal keys in each space with its tag there, so the
//! same key can name a goal in each. [`locate`] looks in every space the scope allows and refuses
//! a key that names a goal in two of them with `ambiguous_key`, naming both goals with their
//! titles, rather than choosing one. An object id names one goal only.

use nocentraldb::{ObjectId, Space};

use super::order::goal_id;
use super::GoalError;
use crate::coordination_keys::GOALS;
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::space_kind::SpaceKind;

/// The kind of space a goal lives in: the board's, which names a goal's space the same way.
pub use crate::board::GoalSpace;

/// Where a goal is looked for: in every space that holds goals, or in one kind of space.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum GoalScope {
    /// The repository space, then the coordination space.
    #[default]
    Any,
    /// The repository space only.
    Repository,
    /// The coordination space only.
    Coordination,
}

impl GoalScope {
    fn allows(self, space: GoalSpace) -> bool {
        match self {
            GoalScope::Any => true,
            GoalScope::Repository => space == GoalSpace::Repository,
            GoalScope::Coordination => space == GoalSpace::Coordination,
        }
    }
}

/// A space goals live in, held.
#[derive(Clone, Copy)]
pub(crate) struct Home<'a> {
    pub(crate) kind: GoalSpace,
    pub(crate) id: SpaceId,
    pub(crate) space: &'a Space,
}

/// A goal [`locate`] found in one of the spaces, as an ambiguous key names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundGoal {
    pub space: GoalSpace,
    pub key: String,
    pub title: String,
    /// Its object id.
    pub id: String,
}

/// The spaces of `opened` that hold goals, held, in the order goals are listed and ranked by:
/// the repository space, then the coordination space (RFC 0013, "`nxs prime`"). The repository
/// space is the first open space when it is one; the coordination space is the open space of
/// that kind.
pub(crate) fn homes(opened: &Opened, scope: GoalScope) -> Vec<Home<'_>> {
    [GoalSpace::Repository, GoalSpace::Coordination]
        .into_iter()
        .filter(|kind| scope.allows(*kind))
        .filter_map(|kind| held(opened, kind))
        .collect()
}

/// The space of `kind` a new goal goes into, which must be held: the repository space, or the
/// coordination space `nexus-flow.toml` names.
pub(crate) fn home(opened: &Opened, kind: GoalSpace) -> Result<Home<'_>, GoalError> {
    match kind {
        GoalSpace::Repository => held(opened, kind).ok_or(GoalError::NoRepositorySpace),
        GoalSpace::Coordination => {
            let (id, space) = super::add::coordination(opened)?;
            Ok(Home { kind, id, space })
        }
    }
}

/// The open space of `kind`, when it is held.
fn held(opened: &Opened, kind: GoalSpace) -> Option<Home<'_>> {
    match kind {
        GoalSpace::Repository => match opened.spaces().first() {
            Some((id, Some(space))) if opened.kind(id) == Some(SpaceKind::Repository) => {
                Some(Home {
                    kind,
                    id: *id,
                    space,
                })
            }
            _ => None,
        },
        GoalSpace::Coordination => super::add::coordination(opened)
            .ok()
            .map(|(id, space)| Home { kind, id, space }),
    }
}

/// The ids of the spaces goals live in for `opened`, held or not: the repository space and the
/// coordination space `nexus-flow.toml` names. A reference into one of them is current.
pub(crate) fn current(opened: &Opened) -> Vec<SpaceId> {
    let mut ids = Vec::new();
    if let Some((id, _)) = opened.spaces().first() {
        if opened.kind(id) == Some(SpaceKind::Repository) {
            ids.push(*id);
        }
    }
    ids.extend(
        opened
            .spaces()
            .iter()
            .map(|(id, _)| *id)
            .find(|id| opened.kind(id) == Some(SpaceKind::Coordination)),
    );
    ids
}

/// The goal `text` names, by key or object id, in the spaces `scope` allows, in the order of
/// [`homes`]. A key that names a goal in two spaces is [`GoalError::AmbiguousGoal`]; a goal no
/// space holds is [`GoalError::GoalNotFound`]. With the coordination scope and no coordination
/// space held, the coordination's own refusal.
pub(crate) async fn locate<'a>(
    opened: &'a Opened,
    text: &str,
    scope: GoalScope,
) -> Result<(Home<'a>, ObjectId), GoalError> {
    let homes = homes(opened, scope);
    if homes.is_empty() {
        return Err(match scope {
            GoalScope::Coordination => home(opened, GoalSpace::Coordination)
                .err()
                .unwrap_or(GoalError::NoCoordinationSpace),
            GoalScope::Repository => GoalError::NoRepositorySpace,
            GoalScope::Any => super::add::coordination(opened)
                .err()
                .unwrap_or(GoalError::NoRepositorySpace),
        });
    }
    let mut found: Vec<(Home<'a>, ObjectId)> = Vec::new();
    for home in homes {
        match goal_id(opened, &home.id, text).await {
            Ok(id) => {
                let live = opened
                    .get(&home.id, GOALS, id)
                    .await?
                    .is_some_and(|o| !o.deleted());
                if live {
                    found.push((home, id));
                }
            }
            Err(GoalError::GoalNotFound { .. }) => {}
            Err(e) => return Err(e),
        }
    }
    match found.len() {
        0 => Err(GoalError::GoalNotFound {
            goal: text.to_owned(),
        }),
        1 => Ok(found.remove(0)),
        _ => {
            let mut goals = Vec::new();
            for (home, id) in &found {
                let object = opened.get(&home.id, GOALS, *id).await?;
                let text = |field: &str| -> Result<String, GoalError> {
                    Ok(object
                        .as_ref()
                        .map(|o| o.get::<&str>(field))
                        .transpose()?
                        .flatten()
                        .unwrap_or_default()
                        .to_owned())
                };
                goals.push(FoundGoal {
                    space: home.kind,
                    key: text("key")?,
                    title: text("title")?,
                    id: id.to_string(),
                });
            }
            Err(GoalError::AmbiguousGoal {
                goal: text.to_owned(),
                goals,
            })
        }
    }
}

/// The key and title of the goal of the repository space of `opened` that `text` names, by key or
/// object id, when it holds one: what a refusal of a repository goal names.
pub(crate) async fn repository_goal(opened: &Opened, text: &str) -> Option<(String, String)> {
    let (home, id) = locate(opened, text, GoalScope::Repository).await.ok()?;
    let object = opened.get(&home.id, GOALS, id).await.ok()??;
    let field = |name: &str| {
        object
            .get::<&str>(name)
            .ok()
            .flatten()
            .unwrap_or_default()
            .to_owned()
    };
    Some((field("key"), field("title")))
}
