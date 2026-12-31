//! Changing a goal's status (RFC 0005, "Status", "The order of the goals in focus"): `status`
//! writes the goal's `status`, `statusBy` and `statusComment`, and `statusAt` when the status is a
//! new one, as one change of the goal's space that touches that goal alone.
//!
//! **Its place.** A goal that goes into focus takes a rank last in the order, or next to the goal
//! `place` names; one that is in focus already keeps its rank unless it is placed. A goal that
//! leaves focus loses its rank, and comes back last unless placed. No other goal's rank is ever
//! written.
//!
//! **Who changes what.** [`person_rule`]: only a person's device sets a status other than
//! `proposed`, or moves a goal; an agent or a sub-agent is refused with
//! `goal_change_needs_a_person` before anything is written. A goal in focus that leaves it moves
//! in the order, so an agent may not set even `proposed` on one.

use nocentraldb::{ObjectId, Value};

use super::add::{me, read};
use super::order::{self, InFocus};
use super::space;
use super::{Goal, GoalError, GoalPlace, GoalScope, GoalStatus, StatusChange};
use crate::coordination_keys::GOALS;
use crate::id::SpaceId;
use crate::members::MemberKind;
use crate::opened::Opened;
use crate::tickets::time;

/// Sets the status of the goal `goal`, by key or object id, as `change` says, and returns the
/// goal with its place in the order.
pub async fn status(opened: &Opened, goal: &str, change: StatusChange) -> Result<Goal, GoalError> {
    if change.place.is_some() && change.status != GoalStatus::Focus {
        return Err(GoalError::PlaceNeedsFocus);
    }
    if change.status == GoalStatus::Moved {
        return Err(GoalError::MovedByHand);
    }
    let (home, id) = space::locate(opened, goal, GoalScope::Any).await?;
    let space_id = home.id;
    let (me, kind) = me(home.space).await?;
    let object =
        opened
            .get(&space_id, GOALS, id)
            .await?
            .ok_or_else(|| GoalError::GoalNotFound {
                goal: goal.to_owned(),
            })?;
    let was = object
        .get::<&str>("status")?
        .and_then(|s| s.parse().ok())
        .unwrap_or(GoalStatus::Later);
    if was == GoalStatus::Moved {
        let to = read(opened, &home, id, &[]).await?.moved_to;
        return Err(GoalError::MovedGoalStays {
            goal: goal.to_owned(),
            to: to.map(|t| t.key.unwrap_or(t.id)).unwrap_or_default(),
        });
    }
    let leaves_focus = was == GoalStatus::Focus && change.status != GoalStatus::Focus;
    let moves = change.place.is_some() || leaves_focus;
    person_rule(kind, Some(change.status), moves)?;
    let in_focus = order::in_focus(opened, &space_id).await?;
    let rank = match (change.status, &change.place) {
        (GoalStatus::Focus, None) if was == GoalStatus::Focus => None,
        (GoalStatus::Focus, place) => {
            let place = place.clone().unwrap_or(GoalPlace::Last);
            Some(Value::from(
                place_rank(opened, &space_id, &in_focus, id, &place).await?,
            ))
        }
        _ => object.get::<&str>("rank")?.map(|_| Value::clear()),
    };
    let comment = change
        .comment
        .as_deref()
        .filter(|c| !c.trim().is_empty())
        .map(Value::from)
        .or_else(|| (change.status != was).then(Value::clear));
    let now = time::now();
    let me = me.to_string();
    opened
        .write(&space_id, |w| {
            let mut values = vec![
                ("status", Value::from(change.status.as_str())),
                ("statusBy", Value::from(me.as_str())),
            ];
            if change.status != was {
                values.push(("statusAt", Value::from(now.as_str())));
            }
            values.extend(rank.map(|rank| ("rank", rank)));
            values.extend(comment.map(|comment| ("statusComment", comment)));
            w.update(GOALS, id, values)
        })
        .await?;
    let in_focus = order::in_focus(opened, &space_id).await?;
    read(opened, &home, id, &in_focus).await
}

/// Whether a member of `kind` may set the status `status`, when it is given, and move a goal in
/// the order, when `moves`: a person's device may do anything; an agent or a sub-agent may set
/// `proposed` and change a goal's text, and nothing else (RFC 0005, "Status").
pub fn person_rule(
    kind: MemberKind,
    status: Option<GoalStatus>,
    moves: bool,
) -> Result<(), GoalError> {
    let changes_focus = status.is_some_and(|s| s != GoalStatus::Proposed);
    match kind {
        MemberKind::Agent | MemberKind::SubAgent if changes_focus || moves => {
            Err(GoalError::GoalChangeNeedsAPerson { kind })
        }
        _ => Ok(()),
    }
}

/// Whether a member of `kind` may set the target date of a goal of `status` (RFC 0014, "A goal's
/// target date"): as for a goal's text in RFC 0013, an agent or a sub-agent sets it only on a
/// `proposed` goal, the one it adds included; only a person changes it on any other.
pub fn target_date_rule(kind: MemberKind, status: GoalStatus) -> Result<(), GoalError> {
    match kind {
        MemberKind::Agent | MemberKind::SubAgent if status != GoalStatus::Proposed => {
            Err(GoalError::GoalChangeNeedsAPerson { kind })
        }
        _ => Ok(()),
    }
}

/// Whether `text` is a target date: a calendar day as `YYYY-MM-DD`.
pub fn is_target_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let number = |range: std::ops::Range<usize>| -> Option<u32> {
        let part = &text[range];
        part.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    };
    let (Some(year), Some(month), Some(day)) = (number(0..4), number(5..7), number(8..10)) else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

/// A target date that is given and not empty is one.
pub(super) fn check_target_date(text: Option<&str>) -> Result<(), GoalError> {
    match text.filter(|t| !t.is_empty() && !is_target_date(t)) {
        Some(text) => Err(GoalError::TargetDateInvalid {
            text: text.to_owned(),
        }),
        None => Ok(()),
    }
}

/// The rank the goal `id` takes at `place` among `in_focus`, the order without the goal itself,
/// so that its own rank bounds nothing. A goal is never placed next to itself.
pub(super) async fn place_rank(
    opened: &Opened,
    space: &SpaceId,
    in_focus: &[InFocus],
    id: ObjectId,
    place: &GoalPlace,
) -> Result<String, GoalError> {
    if let GoalPlace::Before(other) | GoalPlace::After(other) = place {
        if order::goal_id(opened, space, other).await? == id {
            return Err(GoalError::PlaceNextToItself);
        }
    }
    let others: Vec<InFocus> = in_focus.iter().filter(|g| g.id != id).cloned().collect();
    order::rank_at(opened, space, &others, place).await
}
