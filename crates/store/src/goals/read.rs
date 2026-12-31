//! Reading goals (RFC 0005, "Public surfaces this RFC brings", "Reading \"the tickets that serve
//! this goal\""; RFC 0013, "Goals"): [`list`] reads the goals of each space that holds them
//! through `byStatus`, once per status, and [`show`] reads one goal by its key or object id with
//! the tickets that serve it.
//!
//! **The order.** The spaces come in the order of [`super::space::homes`]: the repository's goals,
//! then the coordination's. In each, the goals in focus come first, in their order, then the
//! `proposed`, `later`,
//! `reached` and `dropped` ones, each status longest-standing first by `statusAt`, then by key
//! and object id. A goal without a status, which only another client writes, is not listed, as
//! the keys of the coordination space do not count it; `show` reads it as `later`.
//!
//! **The tickets.** A goal's tickets are those of this repository's space with a `serves`
//! reference to it, each once, none deleted or archived: `nxs ticket list --goal` lists the same
//! ones. `list` gives their number and `show` the tickets themselves, in key order; both give
//! `None` when the database holds no repository space.
//!
//! **The requests.** `show` gives the requests that serve a coordination goal through RFC 0009's
//! `byGoal` index, of every status, each with its status, in the order of `nxs request list`. A
//! request serves no repository goal.

use std::cmp::Ordering;

use nocentraldb::{Object, Reference as Target, Value};

use super::add::{consumers, goal_in, read, repository_held};
use super::order::{self, BY_STATUS};
use super::space::{self, Home};
use super::{
    Goal, GoalDetail, GoalError, GoalFilter, GoalScope, GoalSpace, GoalStatus, GoalTicket,
};
use crate::coordination_keys::GOALS;
use crate::opened::Opened;
use crate::requests;
use crate::tickets::{self, keys, TicketError, TicketQuery};

/// The statuses a list gives without a filter, and those `all` adds.
const SHOWN: [GoalStatus; 3] = [GoalStatus::Focus, GoalStatus::Proposed, GoalStatus::Later];
const CLOSED: [GoalStatus; 3] = [GoalStatus::Reached, GoalStatus::Dropped, GoalStatus::Moved];

/// The goals of the spaces of `opened` that `filter` names, in the module's order. Without a
/// space that holds goals, the coordination space's refusal, as before repository goals.
pub async fn list(opened: &Opened, filter: &GoalFilter) -> Result<Vec<Goal>, GoalError> {
    let homes = space::homes(opened, filter.scope);
    if homes.is_empty() {
        return Err(match filter.scope {
            GoalScope::Repository => GoalError::NoRepositorySpace,
            _ => super::add::coordination(opened)
                .err()
                .unwrap_or(GoalError::NoCoordinationSpace),
        });
    }
    let mut goals = Vec::new();
    for home in &homes {
        goals.extend(list_in(opened, home, filter).await?);
    }
    Ok(goals)
}

/// The goals of the space `home` that `filter` names, in the module's order.
async fn list_in(
    opened: &Opened,
    home: &Home<'_>,
    filter: &GoalFilter,
) -> Result<Vec<Goal>, GoalError> {
    let space = home.id;
    let mut wanted: Vec<GoalStatus> = if filter.statuses.is_empty() {
        SHOWN.to_vec()
    } else {
        filter.statuses.clone()
    };
    if filter.all {
        wanted.extend(CLOSED);
    }
    // Every goal is read, so that a key two goals hold is told apart among all of them.
    let mut objects: Vec<Object> = Vec::new();
    for status in GoalStatus::ALL {
        let found = opened
            .find(&space, GOALS, BY_STATUS, vec![Value::from(status.as_str())])
            .await?;
        objects.extend(found.into_iter().filter(|o| !o.deleted()));
    }
    let held: Vec<(String, _)> = objects
        .iter()
        .map(|o| Ok((o.get::<&str>("key")?.unwrap_or_default().to_owned(), o.id())))
        .collect::<Result<_, GoalError>>()?;
    let shown = keys::shown(&held);
    let in_focus = order::in_focus(opened, &space).await?;
    let counts = repository_held(opened);
    let consumers = consumers(opened, home).await?;
    let mut goals = Vec::new();
    for (object, key) in objects.iter().zip(shown) {
        let mut goal = goal_in(opened, object, home, &consumers).await?;
        if !wanted.contains(&goal.status) {
            continue;
        }
        goal.key = key;
        goal.position = order::position(&in_focus, object.id());
        if counts {
            let target = Target::new(space.0, object.id());
            goal.tickets = Some(count(serving(opened, target).await?.len()));
        }
        goals.push(goal);
    }
    goals.sort_by(by_place);
    Ok(goals)
}

/// The goal `text` names, by key or object id, in the spaces `scope` allows, with the tickets of
/// this repository that serve it.
pub async fn show(opened: &Opened, text: &str, scope: GoalScope) -> Result<GoalDetail, GoalError> {
    let (home, id) = space::locate(opened, text, scope).await?;
    let space = home.id;
    if opened
        .get(&space, GOALS, id)
        .await?
        .is_none_or(|o| o.deleted())
    {
        return Err(GoalError::GoalNotFound {
            goal: text.to_owned(),
        });
    }
    let in_focus = order::in_focus(opened, &space).await?;
    let mut goal = read(opened, &home, id, &in_focus).await?;
    let tickets = if repository_held(opened) {
        let query = TicketQuery {
            goal: Some(id.to_string()),
            ..TicketQuery::default()
        };
        let page = tickets::list(opened, query).await.map_err(from_ticket)?;
        Some(
            page.items
                .into_iter()
                .map(|t| GoalTicket {
                    id: t.id,
                    key: t.key,
                    title: t.title,
                    status: t.status,
                    ready: t.derived.ready,
                    done: t.derived.done,
                    on_main: t.derived.on_main,
                })
                .collect::<Vec<_>>(),
        )
    } else {
        None
    };
    goal.tickets = tickets.as_ref().map(|t| count(t.len()));
    let requests = match home.kind {
        GoalSpace::Coordination => {
            requests::serving_goal(opened, id)
                .await
                .map_err(|e| GoalError::Database {
                    message: e.to_string(),
                })?
        }
        GoalSpace::Repository => Vec::new(),
    };
    Ok(GoalDetail {
        goal,
        tickets,
        requests,
    })
}

/// The tickets of this repository that serve the goal `target`, those that served the repository
/// goal it came from included, each once.
pub(super) async fn serving(
    opened: &Opened,
    target: Target,
) -> Result<Vec<nocentraldb::ObjectId>, GoalError> {
    let mut found = tickets::serving(opened, target)
        .await
        .map_err(from_ticket)?;
    if let Some(from) = super::links::came_from(opened, target).await? {
        for ticket in tickets::serving(opened, from).await.map_err(from_ticket)? {
            if !found.contains(&ticket) {
                found.push(ticket);
            }
        }
    }
    Ok(found)
}

pub(super) fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// A ticket read's error as a goal read's: a goal it could not resolve as itself, anything else
/// as the database's.
fn from_ticket(e: TicketError) -> GoalError {
    match e {
        TicketError::Goal(e) => e,
        e => GoalError::Database {
            message: e.to_string(),
        },
    }
}

/// The order of [`list`]: by status in the order of [`GoalStatus::ALL`] with `focus` first, the
/// goals in focus by their place, the others by `statusAt`, then key, then object id.
fn by_place(a: &Goal, b: &Goal) -> Ordering {
    let tier = |g: &Goal| match g.status {
        GoalStatus::Focus => 0,
        GoalStatus::Proposed => 1,
        GoalStatus::Later => 2,
        GoalStatus::Reached => 3,
        GoalStatus::Dropped => 4,
        GoalStatus::Moved => 5,
    };
    tier(a)
        .cmp(&tier(b))
        .then_with(|| a.position.cmp(&b.position))
        .then_with(|| a.status_at.cmp(&b.status_at))
        .then_with(|| a.key.cmp(&b.key))
        .then_with(|| a.id.cmp(&b.id))
}
