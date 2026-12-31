//! The order of the goals in focus as the local copy holds it (RFC 0005, "The order of the goals
//! in focus"): read through `byStatus` with `status = "focus"`, ordered by [`Place`], and the rank
//! a goal takes at a [`GoalPlace`] in it.
//!
//! A rank lies strictly between the ranks of the goals it is placed between. Goals that share a
//! rank, as two people placing goals into one gap offline leave them, have no rank between them,
//! so a goal placed before one of them goes before them all, and one placed after goes after them
//! all. A goal in focus whose rank is missing or no rank, which only another client writes, sorts
//! by an empty rank and bounds no new rank.

use nocentraldb::{Object, ObjectId, Value};

use super::rank::{rank_between, Place};
use super::{GoalError, GoalPlace, GoalStatus};
use crate::coordination_keys::{self, GOALS};
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::tickets::keys::KeyError;

/// The index of the goals by status, then rank.
pub(super) const BY_STATUS: &str = "byStatus";

/// A goal in focus, as its place in the order needs it.
#[derive(Debug, Clone)]
pub(super) struct InFocus {
    pub(super) id: ObjectId,
    pub(super) key: String,
    pub(super) title: String,
    pub(super) rank: Option<String>,
}

impl InFocus {
    /// Its rank, when it is one a new rank can lie next to.
    fn bound(&self) -> Option<&str> {
        self.rank
            .as_deref()
            .filter(|rank| rank_between(Some(rank), None).is_ok())
    }
}

/// The goals in focus of the open coordination space `space`, in their order.
pub(super) async fn in_focus(opened: &Opened, space: &SpaceId) -> Result<Vec<InFocus>, GoalError> {
    let objects = opened
        .find(
            space,
            GOALS,
            BY_STATUS,
            vec![Value::from(GoalStatus::Focus.as_str())],
        )
        .await?;
    let mut goals = objects
        .iter()
        .map(in_focus_of)
        .collect::<Result<Vec<_>, _>>()?;
    goals.sort_by(|a, b| {
        let (a_id, b_id) = (a.id.to_string(), b.id.to_string());
        Place {
            rank: a.rank.as_deref().unwrap_or_default(),
            key: &a.key,
            object_id: &a_id,
        }
        .cmp(&Place {
            rank: b.rank.as_deref().unwrap_or_default(),
            key: &b.key,
            object_id: &b_id,
        })
    });
    Ok(goals)
}

fn in_focus_of(object: &Object) -> Result<InFocus, GoalError> {
    Ok(InFocus {
        id: object.id(),
        key: object.get::<&str>("key")?.unwrap_or_default().to_owned(),
        title: object.get::<&str>("title")?.unwrap_or_default().to_owned(),
        rank: object.get::<&str>("rank")?.map(str::to_owned),
    })
}

/// The rank a goal takes at `place` among `order`, the goals in focus in their order. A goal to
/// go next to is named by key or object id, and must be in focus.
pub(super) async fn rank_at(
    opened: &Opened,
    space: &SpaceId,
    order: &[InFocus],
    place: &GoalPlace,
) -> Result<String, GoalError> {
    let bounds: Vec<&str> = order.iter().filter_map(InFocus::bound).collect();
    let (low, high) = match place {
        GoalPlace::First => (None, bounds.first().copied()),
        GoalPlace::Last => (bounds.last().copied(), None),
        GoalPlace::Before(text) => {
            let at = index_of(opened, space, order, text).await?;
            let high = order[at..].iter().find_map(InFocus::bound);
            let low = bounds
                .iter()
                .rev()
                .find(|rank| high.is_none_or(|high| **rank < high))
                .copied();
            (low, high)
        }
        GoalPlace::After(text) => {
            let at = index_of(opened, space, order, text).await?;
            let low = order[..=at].iter().rev().find_map(InFocus::bound);
            let high = bounds
                .iter()
                .find(|rank| low.is_none_or(|low| **rank > low))
                .copied();
            (low, high)
        }
    };
    rank_between(low, high).map_err(|e| GoalError::Database {
        message: format!("no rank fits between the goals in focus: {e:?}"),
    })
}

/// Where in `order` the goal `text` names stands.
async fn index_of(
    opened: &Opened,
    space: &SpaceId,
    order: &[InFocus],
    text: &str,
) -> Result<usize, GoalError> {
    let id = goal_id(opened, space, text).await?;
    order
        .iter()
        .position(|goal| goal.id == id)
        .ok_or_else(|| GoalError::NotInFocus {
            goal: text.to_owned(),
        })
}

/// The object id of the goal `text` names, by key or object id, in the open coordination space
/// `space`.
pub(super) async fn goal_id(
    opened: &Opened,
    space: &SpaceId,
    text: &str,
) -> Result<ObjectId, GoalError> {
    let not_found = || GoalError::GoalNotFound {
        goal: text.to_owned(),
    };
    let keyed = match coordination_keys::resolve(opened, space, text).await {
        Ok(keyed) => keyed,
        Err(KeyError::KeyNotFound { .. }) => return Err(not_found()),
        Err(e) => return Err(e.into()),
    };
    if keyed.collection != GOALS {
        return Err(not_found());
    }
    Ok(keyed.id)
}

/// The place of the goal `id` among `order`, `1` for the first; `None` when it is not in focus.
pub(super) fn position(order: &[InFocus], id: ObjectId) -> Option<u32> {
    order
        .iter()
        .position(|goal| goal.id == id)
        .map(|at| at as u32 + 1)
}

/// The object ids of the goals in focus of the open space `space`, in their order: the board
/// reads a goal's place by it (RFC 0014, "The order").
pub(crate) async fn focus_order(
    opened: &Opened,
    space: &SpaceId,
) -> Result<Vec<ObjectId>, GoalError> {
    Ok(in_focus(opened, space)
        .await?
        .into_iter()
        .map(|g| g.id)
        .collect())
}
