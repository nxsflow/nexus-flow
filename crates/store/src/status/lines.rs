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

/// Which part of the note a line belongs to. The kinds sort in the order of the note, a kind
/// this version does not know after the five it knows.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ItemKind {
    Changed,
    Works,
    Waits,
    Decided,
    Blocked,
    /// A kind a later version wrote, which this version reads but does not know (RFC 0007,
    /// "`statusItem`"), with its name when the reader can read it. A reader cannot write it.
    Unknown(Option<String>),
}

impl ItemKind {
    /// The kind as `nxs` prints it; `None` for an unknown kind whose name the reader cannot
    /// read.
    pub fn name(&self) -> Option<&str> {
        Some(match self {
            ItemKind::Changed => "changed",
            ItemKind::Works => "works",
            ItemKind::Waits => "waits",
            ItemKind::Decided => "decided",
            ItemKind::Blocked => "blocked",
            ItemKind::Unknown(name) => return name.as_deref(),
        })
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
    let within = |time: &Option<String>| {
        time.as_deref()
            .is_some_and(|t| t > span.since.as_str() && t <= span.until.as_str())
    };
    let mut closed: Vec<&Ticket> = tickets
        .iter()
        .filter(|t| t.status == "closed" && within(&t.closed_at))
        .collect();
    closed.sort_by(|a, b| a.closed_at.cmp(&b.closed_at));
    let mut changed: Vec<&Ticket> = tickets
        .iter()
        .filter(|t| t.status != "closed" && within(&t.updated_at))
        .collect();
    changed.sort_by(|a, b| a.updated_at.cmp(&b.updated_at));
    let blocked = tickets.iter().filter(|t| {
        t.derived
            .flags
            .iter()
            .any(|f| BLOCKING.contains(&f.as_str()))
    });
    let mut items = Vec::new();
    push(
        &mut items,
        ItemKind::Changed,
        closed.into_iter().chain(changed),
        None,
    );
    push(&mut items, ItemKind::Waits, queue.iter(), Some(true));
    for (decision, position) in decided.iter().zip(1..) {
        items.push(StatusItem {
            kind: ItemKind::Decided,
            position,
            text: cut(&decision.title),
            target: Some(ItemTarget::Decision(DecisionTarget {
                id: decision.id.clone(),
                label: decision.handle.clone(),
                in_force: decision.in_force,
            })),
            open: None,
        });
    }
    push(&mut items, ItemKind::Blocked, blocked, None);
    items
}

/// Adds a line of `kind` for each of `tickets`, in their order, to `items`.
fn push<'a>(
    items: &mut Vec<StatusItem>,
    kind: ItemKind,
    tickets: impl Iterator<Item = &'a Ticket>,
    open: Option<bool>,
) {
    for (ticket, position) in tickets.zip(1..) {
        items.push(StatusItem {
            kind: kind.clone(),
            position,
            text: cut(&ticket.title),
            target: Some(ItemTarget::Ticket(TicketTarget {
                id: ticket.id.clone(),
                label: ticket.key.clone(),
                status: ticket.status.clone(),
                done: ticket.derived.done,
                on_main: ticket.derived.on_main,
            })),
            open,
        });
    }
}

/// `text` on one line, cut to [`TEXT_LIMIT`] characters.
pub(super) fn cut(text: &str) -> String {
    text.lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(TEXT_LIMIT)
        .collect()
}
