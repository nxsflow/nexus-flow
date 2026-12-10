//! The `next` order (RFC 0002, "What the model is generated from"), which `list --sort rank`
//! sorts by: status, claimed work first; the position of the goal in focus the ticket ranks by,
//! goal 1's work first and a ticket in no goal's focus last (RFC 0005, "Ranking"); priority, an
//! unset one after `P4`; type, in the order `epic`, `bug`, `question`, `decision`, `feature`,
//! `chore`; due date, the soonest first and an unset one last; then the key. For a reader whose
//! `focus` is `null` no ticket has a goal in focus, so the second key orders nothing.

use std::cmp::Ordering;

use super::check::TYPES;
use super::summary::by_key;
use super::time;
use super::Ticket;

/// The statuses in the order `next` ranks them.
const STATUSES: [&str; 3] = ["in_progress", "open", "closed"];

/// `a` against `b` in the `next` order.
pub(super) fn by_rank(a: &Ticket, b: &Ticket) -> Ordering {
    let status = |t: &Ticket| position(&STATUSES, &t.status);
    let goal = |t: &Ticket| {
        t.derived
            .focus_goal
            .as_ref()
            .map_or(i64::MAX, |g| g.position)
    };
    let priority = |t: &Ticket| t.priority.unwrap_or(i64::MAX);
    let kind = |t: &Ticket| position(&TYPES, &t.kind);
    let due = |t: &Ticket| t.due.as_deref().and_then(time::seconds).unwrap_or(i64::MAX);
    status(a)
        .cmp(&status(b))
        .then_with(|| goal(a).cmp(&goal(b)))
        .then_with(|| priority(a).cmp(&priority(b)))
        .then_with(|| kind(a).cmp(&kind(b)))
        .then_with(|| due(a).cmp(&due(b)))
        .then_with(|| by_key(&a.key, &b.key))
}

/// Where `text` stands in `order`; after every one when it is none of them.
fn position(order: &[&str], text: &str) -> usize {
    order.iter().position(|o| *o == text).unwrap_or(order.len())
}
