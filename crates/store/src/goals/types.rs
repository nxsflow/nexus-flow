//! A goal as the store writes and reads it (RFC 0005, "The goal", "Status", "Public surfaces this
//! RFC brings").

use std::fmt;
use std::str::FromStr;

/// Where a goal stands (RFC 0005, "Status").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GoalStatus {
    /// An agent suggested it; a person has not yet decided whether the group pursues it.
    Proposed,
    /// In focus: work that serves it goes first, in the goals' order.
    Focus,
    /// The group pursues it, but not now.
    Later,
    /// What `reachedWhen` names is true.
    Reached,
    /// No longer pursued.
    Dropped,
    /// Moved to the coordination space, where its `movedTo` names it (RFC 0013, "Moving a goal
    /// to the coordination"); only `nxs goal move` sets it.
    Moved,
}

impl GoalStatus {
    /// Every status, in the order RFC 0005 lists them, then RFC 0013's `moved`.
    pub const ALL: [GoalStatus; 6] = [
        GoalStatus::Proposed,
        GoalStatus::Focus,
        GoalStatus::Later,
        GoalStatus::Reached,
        GoalStatus::Dropped,
        GoalStatus::Moved,
    ];

    /// The status as it is stored and printed.
    pub fn as_str(self) -> &'static str {
        match self {
            GoalStatus::Proposed => "proposed",
            GoalStatus::Focus => "focus",
            GoalStatus::Later => "later",
            GoalStatus::Reached => "reached",
            GoalStatus::Dropped => "dropped",
            GoalStatus::Moved => "moved",
        }
    }
}

impl fmt::Display for GoalStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A text that is none of the statuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotAGoalStatus {
    pub text: String,
}

impl fmt::Display for NotAGoalStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:?} is no goal status; one of proposed, focus, later, reached, dropped, moved",
            self.text
        )
    }
}

impl std::error::Error for NotAGoalStatus {}

impl FromStr for GoalStatus {
    type Err = NotAGoalStatus;

    fn from_str(text: &str) -> Result<Self, NotAGoalStatus> {
        GoalStatus::ALL
            .into_iter()
            .find(|s| s.as_str() == text)
            .ok_or_else(|| NotAGoalStatus {
                text: text.to_owned(),
            })
    }
}

/// Where a goal goes among the goals in focus (RFC 0005, "The order of the goals in focus"):
/// first, last, or right before or after the goal a key or object id names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoalPlace {
    First,
    Last,
    Before(String),
    After(String),
}

/// A goal to add (RFC 0005, `nxs goal add`). `focus` puts it into focus at its place; a goal an
/// agent adds may not be.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewGoal {
    /// The goal in one line.
    pub title: String,
    /// Why it matters, Markdown.
    pub description: Option<String>,
    /// What "reached" means, as a check a person can make.
    pub reached_when: Option<String>,
    /// Who answers for it: `member:<member id>` or `account:<fingerprint>`.
    pub owner: Option<String>,
    /// Its place among the goals in focus, for a goal added in focus; `None` adds it `later`, or
    /// `proposed` for an agent.
    pub focus: Option<GoalPlace>,
    /// The date it is to be reached by, `YYYY-MM-DD` (RFC 0014, "A goal's target date").
    pub target_date: Option<String>,
    /// Adds it to the coordination space instead of the repository space (RFC 0013, "Goals").
    pub coordination: bool,
    /// For a coordination goal, the name of the repository it serves; it needs one.
    pub consumer: Option<String>,
    /// For a coordination goal, the names of the repositories that likely contribute to it.
    pub contributors: Vec<String>,
}

/// A goal, with the keys RFC 0005 prints for one and its description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Goal {
    /// Its object id.
    pub id: String,
    /// Its readable id, such as `cb.3`.
    pub key: String,
    pub title: String,
    pub description: Option<String>,
    pub reached_when: Option<String>,
    /// Its status; a goal stored without one reads as `later`.
    pub status: GoalStatus,
    /// Its place among the goals in focus, `1` for the first; `None` when it is not in focus.
    pub position: Option<u32>,
    pub status_at: Option<String>,
    pub status_comment: Option<String>,
    /// The member id of the member that set the status and the rank.
    pub status_by: Option<String>,
    pub owner: Option<String>,
    pub created_at: Option<String>,
    /// The member id of the member that created it.
    pub created_by: Option<String>,
    /// Whether concurrent writes left its status or rank in conflict; `None` until NoCentralDB
    /// can inspect a space (NEX-209), since it cannot be detected before.
    pub conflict: Option<bool>,
    /// The number of this repository's tickets that serve it; `None` without a repository space.
    pub tickets: Option<u32>,
    /// The date it is to be reached by, `YYYY-MM-DD`; `None` for none (RFC 0014, "A goal's target
    /// date").
    pub target_date: Option<String>,
    /// The space it lives in (RFC 0013, "Goals").
    pub space: super::GoalSpace,
    /// For a coordination goal, the name of the repository it serves; `None` for a repository
    /// goal, and for a coordination goal added before goals named one.
    pub consumer: Option<String>,
    /// For a coordination goal, the names of the repositories that contribute to it, in the
    /// order they were added; empty for a repository goal.
    pub contributors: Vec<String>,
    /// For a goal that moved, the coordination goal it became.
    pub moved_to: Option<MovedTo>,
    /// For a coordination goal a move created, the repository goal it came from.
    pub moved_from: Option<MovedFrom>,
}

/// Where a moved goal went: the coordination goal, by id, and its key and title where the
/// database holds that space, `None` both where it does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovedTo {
    /// The coordination space's id.
    pub space: String,
    /// The coordination goal's object id.
    pub id: String,
    pub key: Option<String>,
    pub title: Option<String>,
}

/// Where a coordination goal came from: the repository goal, by id, the name the coordination
/// records for its repository, and its key where the database holds that repository space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovedFrom {
    /// The repository space's id.
    pub space: String,
    /// The repository goal's object id.
    pub id: String,
    /// The repository's name in the coordination; `None` when it records none for the space.
    pub repository: Option<String>,
    pub key: Option<String>,
}

/// A change of a goal's status (RFC 0005, `nxs goal status`). `place` puts a goal that goes into
/// focus next to another; without one it goes last, or keeps its place when it is in focus
/// already. `comment` is why the status changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusChange {
    pub status: GoalStatus,
    pub place: Option<GoalPlace>,
    pub comment: Option<String>,
}

/// A change of a goal's text, or of its place among the goals in focus (RFC 0005,
/// `nxs goal edit`). A field that is `None` stays as it is; a blank description, `reached_when`
/// or owner unsets it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GoalEdit {
    pub title: Option<String>,
    pub description: Option<String>,
    pub reached_when: Option<String>,
    pub owner: Option<String>,
    /// Where the goal moves among the goals in focus; it must be in focus.
    pub place: Option<GoalPlace>,
    /// Its new target date, `YYYY-MM-DD`; an empty one clears it.
    pub target_date: Option<String>,
    /// For a coordination goal, the name of the repository it serves.
    pub consumer: Option<String>,
}

/// Which goals a list gives (RFC 0005, `nxs goal list`). By default the goals in focus, proposed
/// or later; `statuses` gives the goals of those statuses instead, and `all` adds the reached and
/// the dropped ones.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GoalFilter {
    /// The statuses to give; empty for `focus`, `proposed` and `later`.
    pub statuses: Vec<GoalStatus>,
    /// Adds the goals that are `reached` or `dropped`.
    pub all: bool,
    /// The spaces to list: both, the repository's first, by default.
    pub scope: super::GoalScope,
}

/// A ticket of this repository that serves a goal, with the keys RFC 0005 prints for one in
/// `nxs goal show`, as RFC 0002 prints them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoalTicket {
    pub id: String,
    pub key: String,
    pub title: String,
    pub status: String,
    /// RFC 0002's derived "ready".
    pub ready: Option<bool>,
    /// RFC 0002's derived "done".
    pub done: Option<bool>,
    /// RFC 0002's derived "on main"; `None` without a checkout.
    pub on_main: Option<bool>,
}

/// A goal as `nxs goal show` prints it: the goal, this repository's tickets that serve it, and
/// the requests that serve it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoalDetail {
    /// The goal; its `tickets` is the number of `tickets`.
    pub goal: Goal,
    /// The tickets that serve it, in key order; `None` without a repository space.
    pub tickets: Option<Vec<GoalTicket>>,
    /// The requests of the coordination space that serve it, of every status, as
    /// `nxs request list` gives them and in its order, seen from the checkout's repository.
    pub requests: Vec<crate::requests::Request>,
}
