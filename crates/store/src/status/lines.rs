//! The lines of a draft (RFC 0007, "Writing a note"): what can be gathered without judgement,
//! each with its kind and target, in the order of each read. `changed` holds the tickets closed in
//! the period, then the tickets that changed in it and are not closed; `waits` the owner's queue;
//! `decided` the decisions dated in the period; `blocked` the tickets flagged `cycle`,
//! `holder_gone` or `pr_closed_unmerged`. `works` stays empty: what works now is a judgement.
//!
//! A line's text is its target's title, cut to 200 characters; the writer rewrites it.

use super::health::Period;
use crate::decisions::Decision;
use crate::tickets::Ticket;

/// The longest a line's text may be, in characters.
pub const TEXT_LIMIT: usize = 200;

/// The flags that put a ticket under `blocked` (RFC 0002, "Derived state").
const BLOCKING: [&str; 3] = ["cycle", "holder_gone", "pr_closed_unmerged"];

/// Which part of the note a line belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ItemKind {
    Changed,
    Works,
    Waits,
    Decided,
    Blocked,
}

impl ItemKind {
    /// The kind as `nxs` prints it.
    pub fn as_str(self) -> &'static str {
        match self {
            ItemKind::Changed => "changed",
            ItemKind::Works => "works",
            ItemKind::Waits => "waits",
            ItemKind::Decided => "decided",
            ItemKind::Blocked => "blocked",
        }
    }
}

/// One line of a note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusItem {
    pub kind: ItemKind,
    /// Its place within its kind, from 1.
    pub position: u32,
    pub text: String,
    /// What it points at; `None` for a line that points at nothing.
    pub target: Option<ItemTarget>,
    /// For a `waits` line, whether what it waits on is still open; `None` for the other kinds.
    pub open: Option<bool>,
}

/// What a line points at, in the note's own space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemTarget {
    Ticket(TicketTarget),
    Decision(DecisionTarget),
}

/// A ticket of this repository, with its current state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketTarget {
    /// Its object id.
    pub id: String,
    /// Its key, such as `ka.42`.
    pub label: String,
    pub status: String,
    pub done: Option<bool>,
    pub on_main: Option<bool>,
}

/// A decision of this repository, with its current state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionTarget {
    /// Its object id.
    pub id: String,
    /// Its handle.
    pub label: String,
    pub in_force: bool,
}

/// The lines gathered from `tickets`, every unarchived ticket, `decided`, the decisions dated in
/// the period, and `queue`, the owner's queue, for the period `span`.
pub fn gather(
    tickets: &[Ticket],
    decided: &[Decision],
    queue: &[Ticket],
    span: &Period,
) -> Vec<StatusItem> {
    let _ = (tickets, decided, queue, span);
    todo!()
}
