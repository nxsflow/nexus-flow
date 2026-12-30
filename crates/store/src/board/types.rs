//! An entry and its thread as the store writes and reads them (RFC 0014, "The entry", "The reply",
//! "Commands").

use std::fmt;

use crate::members::MemberKind;
use crate::requests::Repository;

/// What an entry is about (RFC 0014, "The entry").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryKind {
    /// A pull request to merge.
    Pr,
    /// A ticket to answer.
    Ticket,
    /// Anything else.
    Other,
}

impl EntryKind {
    /// The kind as it is stored and printed.
    pub fn as_str(self) -> &'static str {
        match self {
            EntryKind::Pr => "pr",
            EntryKind::Ticket => "ticket",
            EntryKind::Other => "other",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<EntryKind> {
        [EntryKind::Pr, EntryKind::Ticket, EntryKind::Other]
            .into_iter()
            .find(|k| k.as_str() == text)
    }
}

impl fmt::Display for EntryKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Where an entry stands (RFC 0014, "The entry").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryState {
    Open,
    /// What it asked has happened.
    Done,
    /// Withdrawn without what it asked having happened.
    Closed,
}

impl EntryState {
    /// Every state.
    pub const ALL: [EntryState; 3] = [EntryState::Open, EntryState::Done, EntryState::Closed];

    /// The state as it is stored and printed.
    pub fn as_str(self) -> &'static str {
        match self {
            EntryState::Open => "open",
            EntryState::Done => "done",
            EntryState::Closed => "closed",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<EntryState> {
        EntryState::ALL.into_iter().find(|s| s.as_str() == text)
    }
}

impl fmt::Display for EntryState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Whose turn it is on an open entry (RFC 0014, "The reply"): the owner's when the thread holds
/// no reply or the newest is a pm's, pm's when the newest is a person's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Turn {
    Owner,
    Pm,
}

impl Turn {
    pub fn as_str(self) -> &'static str {
        match self {
            Turn::Owner => "owner",
            Turn::Pm => "pm",
        }
    }
}

/// The kind of space a goal lives in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GoalSpace {
    Coordination,
    Repository,
}

impl GoalSpace {
    pub fn as_str(self) -> &'static str {
        match self {
            GoalSpace::Coordination => "coordination",
            GoalSpace::Repository => "repository",
        }
    }
}

/// Where a reader took a goal's fields from: the goal itself, or the entry's snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GoalSource {
    Ref,
    Snapshot,
}

impl GoalSource {
    pub fn as_str(self) -> &'static str {
        match self {
            GoalSource::Ref => "ref",
            GoalSource::Snapshot => "snapshot",
        }
    }
}

/// The goal an entry serves, as a reader reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryGoal {
    pub key: String,
    pub title: String,
    /// Its place among the goals in focus of its space, `1` first; `None` when not in focus.
    pub position: Option<u32>,
    /// `YYYY-MM-DD`.
    pub target_date: Option<String>,
    pub space: GoalSpace,
    pub source: GoalSource,
}

/// Why an open entry with the owner's turn is not shown (RFC 0014, "Whether an entry is shown").
/// The board's first step holds none: every such entry is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HeldReason {
    Merged,
    NotChecked,
    HeadMoved,
    ChecksPending,
    ChecksFailed,
    ConflictBase,
    ConflictsWith,
    LaneBusy,
}

impl HeldReason {
    pub fn as_str(self) -> &'static str {
        match self {
            HeldReason::Merged => "merged",
            HeldReason::NotChecked => "not_checked",
            HeldReason::HeadMoved => "head_moved",
            HeldReason::ChecksPending => "checks_pending",
            HeldReason::ChecksFailed => "checks_failed",
            HeldReason::ConflictBase => "conflict_base",
            HeldReason::ConflictsWith => "conflicts_with",
            HeldReason::LaneBusy => "lane_busy",
        }
    }
}

/// A held entry's reason, and the keys of the entries it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub reason: HeldReason,
    pub entries: Vec<String>,
}

/// A member, by its tag and role in the coordination space, never its member id (RFC 0013's
/// `Person`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// `member`, or `text` for a writer the space no longer names, whose text is kept.
    pub kind: String,
    /// The member's tag, such as `ka`; `None` for a member with none.
    pub name: Option<String>,
    /// The member's role, such as `pm` or `owner`; `None` when the space records none.
    pub role: Option<String>,
    /// Whether it is a person's device, an agent or a sub-agent; `None` for a member that is no
    /// longer one of the space (NXS-676).
    pub member_kind: Option<MemberKind>,
}

/// An entry, with the fields RFC 0014 prints for one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardEntry {
    /// Its object id.
    pub id: String,
    /// Its readable id, such as `ka.12`.
    pub key: String,
    pub kind: EntryKind,
    /// The posting repository.
    pub repository: Repository,
    pub pr: Option<i64>,
    pub head: Option<String>,
    pub first_head: Option<String>,
    /// `head` differs from `first_head`.
    pub changed: bool,
    pub ticket: Option<String>,
    pub ticket_priority: Option<i64>,
    pub url: Option<String>,
    /// Derived from the repository's origin and `pr`, or from `ticket` and the repository's
    /// ticket link; `None` when none can be built.
    pub link: Option<String>,
    pub summary: String,
    pub goal: Option<EntryGoal>,
    /// 0 to 4.
    pub priority: i64,
    pub state: EntryState,
    /// `None` when not open.
    pub turn: Option<Turn>,
    pub shown: bool,
    pub held: Option<Held>,
    pub code: bool,
    pub expedite: bool,
    /// Since when it was shown with the owner's turn; `None` when it is not.
    pub waiting_since: Option<String>,
    /// The number of its replies, `state` records left out.
    pub replies: u32,
    pub chat: Option<String>,
    pub created_at: String,
    pub created_by: Person,
    pub state_at: Option<String>,
    pub state_by: Option<Person>,
    /// Whether concurrent writes left its fields in conflict; `false` until NoCentralDB can
    /// inspect a space (NEX-209).
    pub conflict: bool,
    /// The link that opens the entry in the browser interface of the relay the reader syncs
    /// through; `None` for a relay without one (RFC 0014, "The entry's link").
    pub entry_link: Option<String>,
    /// The coordination space it lives in.
    pub space: String,
}

/// What a thread item is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReplyKind {
    Reply,
    /// The record of a change of state, priority or head.
    State,
}

impl ReplyKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ReplyKind::Reply => "reply",
            ReplyKind::State => "state",
        }
    }
}

/// Who wrote a thread item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Person,
    Pm,
}

impl Side {
    pub fn as_str(self) -> &'static str {
        match self {
            Side::Person => "person",
            Side::Pm => "pm",
        }
    }
}

/// One item of an entry's thread. It is never changed after it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardReply {
    pub id: String,
    pub kind: ReplyKind,
    pub body: String,
    pub side: Side,
    pub author: Person,
    pub at: String,
    /// On the record of a change of state, the new state; `None` otherwise.
    pub state: Option<EntryState>,
    /// On the record of a change of priority, the new priority, 0 to 4; `None` otherwise.
    pub priority: Option<i64>,
}

/// An entry as `nxs needs-owner show` prints it: the entry and its thread, oldest first. Its latest
/// check is the board's third step's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardDetail {
    pub entry: BoardEntry,
    pub thread: Vec<BoardReply>,
}

/// The goal a post names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum GoalChoice {
    /// None given: the ticket's goal in focus that ranks it, when `nxs` can resolve the ticket.
    #[default]
    Unset,
    /// The goal, by key or object id.
    Goal(String),
    /// It serves no goal.
    NoGoal,
}

/// An entry to post (`nxs needs-owner post`). The kind follows from `pr`, `ticket` alone or `url`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoardPost {
    pub pr: Option<i64>,
    pub ticket: Option<String>,
    pub url: Option<String>,
    pub summary: String,
    /// 0 to 4.
    pub priority: i64,
    pub goal: GoalChoice,
    pub chat: Option<String>,
    /// In the interim, for a ticket outside nexus-flow: its priority, 0 to 4.
    pub ticket_priority: Option<i64>,
}

/// Which entries a list gives (`nxs needs-owner list`). By default the shown entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoardFilter {
    /// Adds the held entries.
    pub held: bool,
    /// The open entries of the repository acted for, with either turn.
    pub mine: bool,
    /// Every entry of every state.
    pub all: bool,
    /// Only the entries of the repository of this name.
    pub repository: Option<String>,
}

/// A change of an entry's state or priority (RFC 0014, "Commands").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoardChange {
    Done {
        comment: Option<String>,
    },
    Reopen {
        reason: String,
    },
    Close {
        reason: String,
    },
    Priority {
        priority: i64,
        reason: Option<String>,
    },
}

/// What a member does on the board, as "Who may read and write what" lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BoardAction {
    Post,
    Reply,
    Done,
    Reopen,
    Close,
    Priority,
}

impl BoardChange {
    /// The action the change is.
    pub fn action(&self) -> BoardAction {
        match self {
            BoardChange::Done { .. } => BoardAction::Done,
            BoardChange::Reopen { .. } => BoardAction::Reopen,
            BoardChange::Close { .. } => BoardAction::Close,
            BoardChange::Priority { .. } => BoardAction::Priority,
        }
    }

    /// The change's verb, as `nxs needs-owner` names it.
    pub fn as_str(&self) -> &'static str {
        match self {
            BoardChange::Done { .. } => "done",
            BoardChange::Reopen { .. } => "reopen",
            BoardChange::Close { .. } => "close",
            BoardChange::Priority { .. } => "priority",
        }
    }
}
