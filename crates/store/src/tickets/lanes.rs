//! The lanes (RFC 0002, "Derived state", "Commands, JSON and the seam"): which tickets each of
//! `next`, `ready`, `blocked`, `deferred`, `closed`, `archived` and `recap` holds, the sorts v1
//! took for it, and its order.
//!
//! - `next(now)`: the ready tickets and the claimed ones that nothing holds up, but the children
//!   of a blocked epic (v1's rule 07a; the owner, NEX-258), which [`super::list`] leaves out;
//!   tiered as v1 tiers it under its default sort, `rank` ([`tiered`]); `--sort id` gives them in
//!   key order.
//! - `ready(now)`, `blocked`, `deferred(now)`: the open tickets the derived state puts there,
//!   `ready` and `blocked` in the `next` order, `deferred` soonest defer date first.
//! - `closed`: the closed tickets that are not archived, newest close first.
//! - `archived`: every archived ticket, of any status, newest archive first.
//! - `recap`: the closed tickets, archived ones included, newest close first, from `since` on;
//!   it takes no sort, as v1's did not.
//!
//! A ticket without the time a lane sorts by comes after every one with it; ties go by key.

use std::cmp::Ordering;

use super::rank::by_rank;
use super::summary::by_key;
use super::time;
use super::{Ticket, TicketError};

/// A list or lane of tickets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lane {
    List,
    Next,
    Ready,
    Blocked,
    Deferred,
    Closed,
    Archived,
    Recap,
}

/// A ticket as the lanes read it.
pub(super) struct Row {
    pub ticket: Ticket,
    /// Whether nothing holds it up, as [`super::summary::Summary`] gives it.
    pub actionable: Option<bool>,
}

const CLOSED: &str = "closed";
const IN_PROGRESS: &str = "in_progress";

impl Lane {
    /// The lane `text` names; `list` when `None`.
    pub(super) fn parse(text: Option<&str>) -> Result<Lane, TicketError> {
        Ok(match text {
            None => Lane::List,
            Some("next") => Lane::Next,
            Some("ready") => Lane::Ready,
            Some("blocked") => Lane::Blocked,
            Some("deferred") => Lane::Deferred,
            Some("closed") => Lane::Closed,
            Some("archived") => Lane::Archived,
            Some("recap") => Lane::Recap,
            Some(other) => {
                return Err(TicketError::NotALane {
                    text: other.to_owned(),
                })
            }
        })
    }

    /// The sort `given` asks for, or the lane's default when `None`; refused when the lane does
    /// not take it.
    pub(super) fn sort(self, given: Option<&str>) -> Result<&'static str, TicketError> {
        let (sorts, named): (&[&'static str], _) = match self {
            Lane::List => (&["id", "rank"], "id or rank"),
            Lane::Next | Lane::Ready | Lane::Blocked => (&["rank", "id"], "rank or id"),
            Lane::Deferred => (&["defer", "id", "rank"], "defer, id or rank"),
            Lane::Closed => (&["closed", "id", "rank"], "closed, id or rank"),
            Lane::Archived => (&["archived", "id", "rank"], "archived, id or rank"),
            Lane::Recap => (&[], "recap takes none: it is always newest close first"),
        };
        match given {
            None if self == Lane::Recap => Ok("closed"),
            None => Ok(sorts[0]),
            Some(text) => {
                sorts
                    .iter()
                    .find(|s| **s == text)
                    .copied()
                    .ok_or_else(|| TicketError::NotASort {
                        text: text.to_owned(),
                        sorts: named,
                    })
            }
        }
    }

    /// Whether the lane holds `row`, with `since` the floor of `recap`, seconds after the epoch.
    pub(super) fn holds(self, row: &Row, since: Option<i64>) -> bool {
        let t = &row.ticket;
        let derived = &t.derived;
        let archived = t.archived_at.is_some();
        match self {
            Lane::List => !archived,
            Lane::Next => row.actionable == Some(true),
            Lane::Ready => derived.ready == Some(true),
            Lane::Blocked => derived.blocked == Some(true),
            Lane::Deferred => derived.deferred == Some(true),
            Lane::Closed => t.status == CLOSED && !archived,
            Lane::Archived => archived,
            Lane::Recap => {
                t.status == CLOSED
                    && since.is_none_or(|floor| seconds(&t.closed_at).is_some_and(|c| c >= floor))
            }
        }
    }
}

/// `items` in the order `sort` names, as [`Lane::sort`] gave it.
pub(super) fn order(sort: &str, items: &mut [Ticket]) {
    match sort {
        "rank" => items.sort_by(by_rank),
        "defer" => items.sort_by(|a, b| by_time(&a.defer_until, &b.defer_until, false, a, b)),
        "closed" => items.sort_by(|a, b| by_time(&a.closed_at, &b.closed_at, true, a, b)),
        "archived" => items.sort_by(|a, b| by_time(&a.archived_at, &b.archived_at, true, a, b)),
        _ => items.sort_by(|a, b| by_key(&a.key, &b.key)),
    }
}

/// `candidates`, the rows `next` holds, in v1's tiers (`docs/specs/next-finish-first-tiers.md`),
/// with `all` every ticket of the space that is not deleted:
///
/// 1. the claimed tickets with no child that is open or in progress, which can close now;
/// 2. each claimed ticket with such a child, a started epic, by its own rank, each followed by
///    its open children among the candidates;
/// 3. the rest of the open candidates.
///
/// Within a tier, and among an epic's children, the `next` order.
pub(super) fn tiered(candidates: Vec<Ticket>, all: &[&Ticket]) -> Vec<Ticket> {
    let unfinished = |key: &str| {
        all.iter()
            .any(|t| t.parent.as_deref() == Some(key) && t.status != CLOSED)
    };
    let (mut started, open): (Vec<Ticket>, Vec<Ticket>) = candidates
        .into_iter()
        .partition(|t| t.status == IN_PROGRESS);
    let (mut epics, mut closeable): (Vec<Ticket>, Vec<Ticket>) =
        started.drain(..).partition(|t| unfinished(&t.key));
    let (mut children, mut rest): (Vec<Ticket>, Vec<Ticket>) = open
        .into_iter()
        .partition(|t| epics.iter().any(|e| t.parent.as_ref() == Some(&e.key)));
    closeable.sort_by(by_rank);
    epics.sort_by(by_rank);
    children.sort_by(by_rank);
    rest.sort_by(by_rank);
    let mut items = closeable;
    for epic in epics {
        let key = epic.key.clone();
        items.push(epic);
        let (theirs, others) = children
            .into_iter()
            .partition(|c| c.parent.as_ref() == Some(&key));
        items.extend::<Vec<Ticket>>(theirs);
        children = others;
    }
    items.extend(rest);
    items
}

/// `a` against `b` by the times `x` and `y`, the latest first when `newest_first`; a ticket
/// without the time after every one with it; then by key.
fn by_time(
    x: &Option<String>,
    y: &Option<String>,
    newest_first: bool,
    a: &Ticket,
    b: &Ticket,
) -> Ordering {
    let by = match (seconds(x), seconds(y)) {
        (Some(x), Some(y)) if newest_first => y.cmp(&x),
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    };
    by.then_with(|| by_key(&a.key, &b.key))
}

fn seconds(text: &Option<String>) -> Option<i64> {
    text.as_deref().and_then(time::seconds)
}
