//! What `nxs status write` takes and what it returns (RFC 0007, "Writing a note", "The library
//! seam"). `NewStatusNote` holds only what the writer may give: `repository`, `author`,
//! `health_computed` and `goals` are written by `nxs`, so they have no field here.

use super::draft::DraftGoal;
use super::health::{Health, HealthBasis};
use super::lines::ItemKind;

/// A note as its writer gives it, in the draft's shape without what `nxs` writes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewStatusNote {
    /// The day the note reports on, `YYYY-MM-DD`.
    pub date: String,
    /// The IANA zone the day is counted in.
    pub time_zone: String,
    /// RFC 3339.
    pub since: String,
    /// RFC 3339.
    pub until: String,
    /// The writer's health; `None` takes the computed one.
    pub health: Option<Health>,
    /// Why `health` differs from the computed one.
    pub health_why: Option<String>,
    pub headline: String,
    pub body: String,
    /// The lines; each line's place within its kind is the order it has here.
    pub items: Vec<NewItem>,
    /// The object id of the note of the same date this note corrects.
    pub corrects: Option<String>,
}

/// A line as its writer gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewItem {
    pub kind: ItemKind,
    pub text: String,
    pub target: Option<NewTarget>,
}

/// What a line points at, as its writer names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewTarget {
    /// A ticket of this space, by key or object id.
    Ticket(String),
    /// A decision of this space, by handle or object id.
    Decision(String),
    /// A pull request, by its `https` URL.
    Pr(String),
    /// An object in another space: a request, a goal or another repository's ticket.
    Elsewhere(Elsewhere),
    /// An object in another space by its key, resolved against the spaces the member holds
    /// other than the repository space.
    ElsewhereKey { kind: ElsewhereKind, key: String },
}

/// An object in another space, by the space's id and the object's id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Elsewhere {
    pub kind: ElsewhereKind,
    pub space: String,
    pub id: String,
    /// The target's readable name, which a reader who cannot resolve it still reads.
    pub label: String,
}

/// Which kind of object an `elsewhere` line points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElsewhereKind {
    Request,
    Goal,
    RemoteTicket,
}

impl ElsewhereKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ElsewhereKind::Request => "request",
            ElsewhereKind::Goal => "goal",
            ElsewhereKind::RemoteTicket => "remote_ticket",
        }
    }
}

/// A stored note, as `nxs status write` returns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusNote {
    /// The note's object id.
    pub id: String,
    /// The repository space's id.
    pub space: String,
    pub repository: Option<String>,
    pub date: String,
    pub time_zone: String,
    pub since: String,
    pub until: String,
    pub health: Option<Health>,
    pub health_computed: Option<Health>,
    pub health_why: Option<String>,
    pub health_basis: Option<HealthBasis>,
    /// What the rule saw for each goal in focus when the note was written.
    pub goals: Vec<DraftGoal>,
    pub headline: String,
    pub body: String,
    /// By kind, then by position.
    pub items: Vec<NoteItem>,
    /// The note this note corrects.
    pub corrects: Option<NoteRef>,
    /// The member id of the writer.
    pub author: String,
}

/// A note named by another: its id and headline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteRef {
    pub id: String,
    pub headline: String,
}

/// A stored line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteItem {
    pub kind: ItemKind,
    /// Its place within its kind, from 1.
    pub position: u32,
    pub text: String,
    pub target: Option<NoteTarget>,
}

/// What a stored line points at, with the label written with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteTarget {
    Ticket {
        id: String,
        label: String,
        status: String,
        done: Option<bool>,
        on_main: Option<bool>,
    },
    Decision {
        id: String,
        label: String,
        in_force: bool,
    },
    Pr {
        url: String,
        label: String,
    },
    Elsewhere(Elsewhere),
}

/// A written note, and the notes of the same day the local copy held already that no note
/// corrects: when there are any, `nxs status write` warns and writes all the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenNote {
    pub note: StatusNote,
    /// The object ids of the other notes of the day, in id order.
    pub same_day: Vec<String>,
}
