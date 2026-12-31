//! Editing a goal (RFC 0005, `nxs goal edit`, "The order of the goals in focus"; RFC 0013,
//! "Goals"): `edit` writes the text fields it is given, the consumer of a coordination goal and,
//! for a goal in focus, its new rank, as one change of the goal's space that touches that goal
//! alone. Any member may change the text of a `proposed` goal; only a person's device changes the
//! title, description, `reachedWhen` or consumer of any other, and moves a goal
//! ([`person_rule`](super::person_rule)). A move writes `statusBy` with the rank, since that field
//! names who set the status and the rank.

use nocentraldb::Value;

use super::add::{check_owner, check_title, consumer, me, read};
use super::space;
use super::status::{check_target_date, person_rule, place_rank, target_date_rule};
use super::{order, Goal, GoalEdit, GoalError, GoalScope, GoalSpace, GoalStatus};
use crate::coordination_keys::GOALS;
use crate::members::MemberKind;
use crate::opened::Opened;

/// Edits the goal `goal`, by key or object id, as `edit` says, and returns it with its place in
/// the order.
pub async fn edit(opened: &Opened, goal: &str, edit: GoalEdit) -> Result<Goal, GoalError> {
    check(&edit)?;
    let (home, id) = space::locate(opened, goal, GoalScope::Any).await?;
    let space_id = home.id;
    let (me, kind) = me(home.space).await?;
    person_rule(kind, None, edit.place.is_some())?;
    let status = read(opened, &home, id, &[]).await?.status;
    if edit.target_date.is_some() {
        target_date_rule(kind, status)?;
    }
    let rewords = edit.title.is_some()
        || edit.description.is_some()
        || edit.reached_when.is_some()
        || edit.consumer.is_some();
    if rewords && status != GoalStatus::Proposed {
        if let MemberKind::Agent | MemberKind::SubAgent = kind {
            return Err(GoalError::GoalChangeNeedsAPerson { kind });
        }
    }
    let consumer = match (home.kind, edit.consumer.as_deref()) {
        (_, None) => None,
        (GoalSpace::Repository, Some(_)) => return Err(GoalError::ConsumerNeedsCoordination),
        (GoalSpace::Coordination, Some(name)) => Some(consumer(opened, &home, name).await?),
    };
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
            if let Some(consumer) = consumer {
                values.push(("consumer", Value::from(consumer)));
            }
            if let Some(rank) = &rank {
                values.push(("rank", Value::from(rank.as_str())));
                values.push(("statusBy", Value::from(me.as_str())));
            }
            w.update(GOALS, id, values)
        })
        .await?;
    let in_focus = order::in_focus(opened, &space_id).await?;
    read(opened, &home, id, &in_focus).await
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
        consumer,
    } = edit;
    if title.is_none()
        && consumer.is_none()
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
