//! The copies of the ticket and the goal an entry carries (RFC 0014, "Snapshots"): a reader
//! without the space a reference points into still reads the ticket's key and priority and the
//! goal's key, title, place, target date and kind of space. Every write of `nxs` to an entry
//! refreshes them from the references first, when the writer holds their spaces; a field the
//! source no longer holds is cleared.

use nocentraldb::{ObjectId, Reference, Value};

use super::read::{position, text};
use super::BoardError;
use crate::coordination_keys::GOALS;
use crate::goals::focus_order;
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::tickets::keys::TICKETS;

/// The snapshot's fields as the sources of `ticket` and `goal` give them now, each source the
/// writer holds; empty for a source it does not hold.
pub(super) async fn values(
    opened: &Opened,
    coordination: &SpaceId,
    ticket: Option<Reference>,
    goal: Option<ObjectId>,
) -> Result<Vec<(&'static str, Value)>, BoardError> {
    let mut values = Vec::new();
    if let Some(reference) = ticket {
        let space = SpaceId(reference.space);
        if opened.held(&space) == Some(true) {
            if let Some(ticket) = opened.get(&space, TICKETS, reference.id).await? {
                if let Some(key) = text(&ticket, "key")? {
                    values.push(("ticket", Value::from(key.as_str())));
                }
                values.push(("ticketPriority", or_clear(ticket.get::<i64>("priority")?)));
            }
        }
    }
    if let Some(id) = goal {
        if let Some(goal) = opened.get(coordination, GOALS, id).await? {
            let focus = focus_order(opened, coordination).await?;
            let place = position(&focus, id).map(i64::from);
            values.push((
                "goalKey",
                Value::from(text(&goal, "key")?.unwrap_or_default().as_str()),
            ));
            values.push((
                "goalTitle",
                Value::from(text(&goal, "title")?.unwrap_or_default().as_str()),
            ));
            values.push(("goalPosition", or_clear(place)));
            values.push((
                "goalTargetDate",
                match text(&goal, "targetDate")? {
                    Some(date) => Value::from(date.as_str()),
                    None => Value::clear(),
                },
            ));
            values.push(("goalSpace", Value::from("coordination")));
        }
    }
    Ok(values)
}

/// The goal of the coordination space `coordination` the entry's `goalRef` names; `None` for a
/// goal of another space.
pub(super) fn goal_in(coordination: &SpaceId, reference: Option<Reference>) -> Option<ObjectId> {
    reference
        .filter(|r| SpaceId(r.space) == *coordination)
        .map(|r| r.id)
}

fn or_clear(value: Option<i64>) -> Value {
    value.map_or_else(Value::clear, Value::from)
}
