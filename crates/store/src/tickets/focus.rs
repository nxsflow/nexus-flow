//! A ticket's `focus` and `focus_goal` (RFC 0005, "Ranking"), for `list`, the lanes and `show`:
//! the goals in focus and their order are read from the reader's copy of the coordination space,
//! the tickets that serve each through `byTarget` in the repository space, and the walk over
//! epics and unresolved dependencies runs in memory ([`crate::derived::focus`]). A reader without
//! a copy of the coordination space gets no focus at all, `null`.

use std::collections::{HashMap, HashSet};

use nocentraldb::{Object, ObjectId, Reference as Target, Value};

use super::create::repository;
use super::keys::TICKETS;
use super::reading::Reading;
use super::refs::{REFERENCES, SERVES};
use super::summary::{links, text};
use super::{Focus, FocusGoal, TicketError};
use crate::derived::focus::{self, Links};
use crate::derived::readiness;
use crate::goals::refs as goals;
use crate::id::SpaceId;
use crate::opened::Opened;

/// The index of the references by their target.
const BY_TARGET: &str = "byTarget";

/// A ticket's focus, as its JSON prints it, and the goal in focus it ranks by.
pub(super) type TicketFocus = (Focus, Option<FocusGoal>);

/// The focus of each of `tickets`, every stored ticket of the open space `space` that is not
/// deleted, by object id; `None` for a reader that holds no copy of the coordination space.
pub(super) async fn read(
    opened: &Opened,
    space: &SpaceId,
    tickets: &[&Object],
    reading: &Reading,
) -> Result<Option<HashMap<ObjectId, TicketFocus>>, TicketError> {
    let Some(order) = goals::in_focus(opened).await? else {
        return Ok(None);
    };
    walked(opened, space, tickets, reading, &order)
        .await
        .map(Some)
}

/// The focus of each of `tickets`, as [`read`] gives it, with `order` the goals in focus in their
/// order. A ticket's focus can come from any ticket that reaches it, so `tickets` holds every one
/// whenever a goal is in focus.
pub(super) async fn walked(
    opened: &Opened,
    space: &SpaceId,
    tickets: &[&Object],
    reading: &Reading,
    order: &[goals::Focused],
) -> Result<HashMap<ObjectId, TicketFocus>, TicketError> {
    let held: HashMap<ObjectId, &Object> = tickets.iter().map(|t| (t.id(), *t)).collect();
    let mut graph = HashMap::new();
    for object in tickets {
        let mut unresolved = Vec::new();
        for dep in links(object, "dependsOn")? {
            let Some(dep_object) = held.get(&dep) else {
                // A deleted dependency is resolved; one the copy does not hold is not walked.
                continue;
            };
            if resolved(opened, space, dep_object, reading).await? != Some(true) {
                unresolved.push(dep);
            }
        }
        let links = Links {
            parent: object.get::<ObjectId>("parent")?,
            unresolved,
        };
        graph.insert(object.id(), links);
    }
    let mut serving = Vec::with_capacity(order.len());
    for goal in order {
        let mut tickets = serves(opened, space, goal.target).await?;
        // A reader follows `movedTo`: what served the goal it came from serves it (RFC 0013).
        if let Some(from) = goal.came_from {
            tickets.extend(serves(opened, space, from).await?);
        }
        serving.push(tickets);
    }
    let walked = focus::walk(&graph, &serving);
    Ok(walked
        .into_iter()
        .map(|(id, (focus, goal))| {
            let goal = goal.map(|at| {
                let goal = &order[at];
                FocusGoal {
                    id: goal.target.id.to_string(),
                    key: goal.key.clone(),
                    title: goal.title.clone(),
                    position: at as i64 + 1,
                }
            });
            (id, (focus, goal))
        })
        .collect())
}

/// The tickets of the open space `space` with a `serves` reference to the goal `target`.
pub(super) async fn serves(
    opened: &Opened,
    space: &SpaceId,
    target: Target,
) -> Result<Vec<ObjectId>, TicketError> {
    let mut tickets = Vec::new();
    for reference in opened
        .find(space, REFERENCES, BY_TARGET, vec![Value::from(target)])
        .await?
    {
        if reference.deleted() || text(&reference, "kind")?.as_deref() != Some(SERVES) {
            continue;
        }
        if let Some(ticket) = reference.get::<ObjectId>("ticket")? {
            tickets.push(ticket);
        }
    }
    Ok(tickets)
}

/// The tickets of the repository space of `opened` that serve the goal `target`, each once, and
/// none that is deleted or archived: the tickets `list` gives for the goal (RFC 0005, "Reading
/// \"the tickets that serve this goal\"").
pub(crate) async fn serving(opened: &Opened, target: Target) -> Result<Vec<ObjectId>, TicketError> {
    let (space, _) = repository(opened)?;
    let mut seen = HashSet::new();
    let mut tickets = Vec::new();
    for id in serves(opened, &space, target).await? {
        if !seen.insert(id) {
            continue;
        }
        let Some(object) = opened.get(&space, TICKETS, id).await? else {
            continue;
        };
        if !object.deleted() && text(&object, "archivedAt")?.is_none() {
            tickets.push(id);
        }
    }
    Ok(tickets)
}

/// Whether the dependency `object` is resolved, as readiness reads it; `None` when not known.
async fn resolved(
    opened: &Opened,
    space: &SpaceId,
    object: &Object,
    reading: &Reading,
) -> Result<Option<bool>, TicketError> {
    let status = text(object, "status")?;
    let resolution = text(object, "resolution")?;
    let on_main = if resolution.as_deref() == Some("done") {
        reading.derived(opened, space, object).await?.1
    } else {
        None
    };
    Ok(readiness::resolved(
        object.deleted(),
        status.as_deref(),
        resolution.as_deref(),
        on_main,
    ))
}
