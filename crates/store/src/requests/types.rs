//! A request as the store writes and reads it (RFC 0009, "The request", "The thread", "Public
//! surfaces this RFC brings").

use std::fmt;
use std::str::FromStr;

use super::Repository;

/// Where a request stands (RFC 0009, "Status").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RequestStatus {
    Open,
    Accepted,
    Declined,
    Done,
}

impl RequestStatus {
    /// Every status, in the order RFC 0009 lists them.
    pub const ALL: [RequestStatus; 4] = [
        RequestStatus::Open,
        RequestStatus::Accepted,
        RequestStatus::Declined,
        RequestStatus::Done,
    ];

    /// The status as it is stored and printed.
    pub fn as_str(self) -> &'static str {
        match self {
            RequestStatus::Open => "open",
            RequestStatus::Accepted => "accepted",
            RequestStatus::Declined => "declined",
            RequestStatus::Done => "done",
        }
    }
}

impl fmt::Display for RequestStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A text that is none of the four statuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotARequestStatus {
    pub text: String,
}

impl fmt::Display for NotARequestStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:?} is no request status; one of open, accepted, declined, done",
            self.text
        )
    }
}

impl std::error::Error for NotARequestStatus {}

impl FromStr for RequestStatus {
    type Err = NotARequestStatus;

    fn from_str(text: &str) -> Result<Self, NotARequestStatus> {
        RequestStatus::ALL
            .into_iter()
            .find(|s| s.as_str() == text)
            .ok_or_else(|| NotARequestStatus {
                text: text.to_owned(),
            })
    }
}

/// How a request stands to the repository a caller acts for (RFC 0009, "Addressed to a
/// repository"): addressed to it, asked by it, or neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Incoming,
    Outgoing,
    Other,
}

impl Direction {
    /// The direction as it is printed.
    pub fn as_str(self) -> &'static str {
        match self {
            Direction::Incoming => "incoming",
            Direction::Outgoing => "outgoing",
            Direction::Other => "other",
        }
    }
}

/// A request to create (RFC 0009, `nxs request create`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewRequest {
    /// The name of the repository asked.
    pub to: String,
    /// What is asked, in one line.
    pub title: String,
    /// The request in full, Markdown.
    pub body: Option<String>,
    /// The goal it serves, by key or object id.
    pub goal: Option<String>,
}

/// Which requests a list gives (RFC 0009, `nxs request list`). By default the repository's
/// requests, incoming and outgoing, that are `open` or `accepted`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RequestFilter {
    /// Only the incoming or only the outgoing requests; `None` for both. `Other` gives none
    /// unless `all` is set.
    pub direction: Option<Direction>,
    /// The statuses to give; empty for `open` and `accepted`.
    pub statuses: Vec<RequestStatus>,
    /// Every request of the coordination space, not only the repository's.
    pub all: bool,
}

/// The goal a request serves, as a request names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestGoal {
    pub id: String,
    pub title: String,
    /// Whether the goal is in focus.
    pub in_focus: bool,
}

/// A request, with the keys RFC 0009 prints for one in `nxs request list`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// Its object id.
    pub id: String,
    /// Its readable id, such as `ka.7`.
    pub key: String,
    pub title: String,
    pub from: Repository,
    pub to: Repository,
    pub direction: Direction,
    pub status: RequestStatus,
    /// Whether concurrent writes left its status in conflict; `None` until NoCentralDB can
    /// inspect a space (NEX-209).
    pub conflict: Option<bool>,
    pub goal: Option<RequestGoal>,
    /// The member id of the member that opened it.
    pub opened_by: String,
    pub opened_at: String,
    pub status_at: String,
    /// The number of its thread entries of kind `comment`.
    pub comments: u32,
}

/// One entry of a request's thread (RFC 0009, "The thread"). It is never changed after it is
/// written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadEntry {
    pub id: String,
    /// `comment`, or `status` for the record of a status change.
    pub kind: String,
    /// For `kind: status`, the new status.
    pub status: Option<RequestStatus>,
    pub body: String,
    /// The member id of the member that wrote it.
    pub author: String,
    pub at: String,
}

/// A ticket of the repository's own whose `request` names the request (RFC 0009, "From a request
/// to tickets").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestTicket {
    pub id: String,
    pub title: String,
    /// `serves` when the request is addressed to the ticket's repository, `waits` otherwise.
    pub relation: String,
    /// RFC 0002's derived "done".
    pub done: Option<bool>,
    /// RFC 0002's derived "on main"; `None` without a checkout.
    pub on_main: Option<bool>,
}

/// A request as `nxs request show` prints it: the request, its body, its thread in order and the
/// repository's tickets for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestDetail {
    pub request: Request,
    pub body: String,
    /// Oldest first.
    pub thread: Vec<ThreadEntry>,
    /// `None` when the database holds no repository space to read tickets from.
    pub tickets: Option<Vec<RequestTicket>>,
}
