//! Editing a goal (RFC 0005, `nxs goal edit`, "The order of the goals in focus"): `edit` writes
//! the text fields it is given and, for a goal in focus, its new rank, as one change of the
//! coordination space that touches that goal alone. Any member may change a goal's text; only a
//! person's device moves a goal ([`person_rule`](super::person_rule)). A move writes `statusBy`
//! with the rank, since that field names who set the status and the rank.

use nocentraldb::Value;

use super::add::{check_owner, check_title, coordination, me, read};
use super::status::{check_target_date, person_rule, place_rank, target_date_rule};
use super::{order, Goal, GoalEdit, GoalError};
use crate::coordination_keys::GOALS;
use crate::opened::Opened;

/// Edits the goal `goal`, by key or object id, as `edit` says, and returns it with its place in
/// the order.
pub async fn edit(opened: &Opened, goal: &str, edit: GoalEdit) -> Result<Goal, GoalError> {
    check(&edit)?;
    let (space_id, space) = coordination(opened)?;
    let (me, kind) = me(space).await?;
    let id = order::goal_id(opened, &space_id, goal).await?;
    person_rule(kind, None, edit.place.is_some())?;
    if edit.target_date.is_some() {
        let status = read(opened, &space_id, id, &[]).await?.status;
        target_date_rule(kind, status)?;
    }
    let in_focus = order::in_focus(opened, &space_id).await?;
    let rank = match &edit.place {
        Some(_) if !in_focus.iter().any(|g| g.id == id) => {
            return Err(GoalError::NotInFocus {
                goal: goal.to_owned(),
            })
        }
        Some(place) => Some(place_rank(opened, &space_id, &in_focus, id, place).await?),
        None => None,
    };
    let me = me.to_string();
    opened
        .write(&space_id, |w| {
            let mut values = Vec::new();
            if let Some(title) = &edit.title {
                values.push(("title", Value::from(title.as_str())));
            }
            let optional = [
                ("description", &edit.description),
                ("reachedWhen", &edit.reached_when),
                ("owner", &edit.owner),
                ("targetDate", &edit.target_date),
            ];
            for (field, value) in optional {
                match value.as_deref() {
                    Some(text) if text.trim().is_empty() => values.push((field, Value::clear())),
                    Some(text) => values.push((field, Value::from(text))),
                    None => {}
                }
            }
            if let Some(rank) = &rank {
                values.push(("rank", Value::from(rank.as_str())));
                values.push(("statusBy", Value::from(me.as_str())));
            }
            w.update(GOALS, id, values)
        })
        .await?;
    let in_focus = order::in_focus(opened, &space_id).await?;
    read(opened, &space_id, id, &in_focus).await
}

/// The edit names something to change, a title it gives is one line and not blank, and an owner
/// it gives is blank or an identity.
fn check(edit: &GoalEdit) -> Result<(), GoalError> {
    let GoalEdit {
        title,
        description,
        reached_when,
        owner,
        place,
        target_date,
    } = edit;
    if title.is_none()
        && description.is_none()
        && reached_when.is_none()
        && owner.is_none()
        && place.is_none()
        && target_date.is_none()
    {
        return Err(GoalError::NothingToChange);
    }
    check_target_date(target_date.as_deref())?;
    if let Some(title) = title {
        check_title(title)?;
    }
    check_owner(owner.as_deref().filter(|o| !o.trim().is_empty()))
}
