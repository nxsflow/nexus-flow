//! Moving a request through its statuses by `nxs`'s rule (RFC 0009, "Status").
//!
//! **The rule.** [`transition_request`] takes a transition only where RFC 0009's table has a row
//! for it: the receiving side accepts an `open` request, declines an `open` or `accepted` one and
//! marks an `accepted` one done; the requesting side reopens a `declined` or `done` one. Every
//! other pair of status and transition, and every transition by the other side or by a repository
//! that is neither side, is refused with [`RequestError::TransitionNotAllowed`], which names the
//! request's status and the transition asked for. A decline and a reopen need a reason that is not
//! blank. NoCentralDB does not enforce the rule: a member that writes through another client is
//! not stopped (decided by the owner, NEX-46).
//!
//! **The change.** A transition writes the request's `status` and `statusAt`, and a thread entry of
//! kind `status` with the new status, the reason or the comment as its body, the member as its
//! `author` and `at` to the microsecond, in one change of the coordination space, from one
//! instant: `statusAt` is that instant to the second. A refusal writes nothing.

use std::fmt;

use nocentraldb::Value;

use super::read::{detail, resolve, COMMENTS};
use super::side::Group;
use super::{Repository, RequestDetail, RequestError, RequestStatus};
use crate::coordination_keys::REQUESTS;
use crate::opened::Opened;
use crate::tickets::time;

/// A move between a request's statuses, by its verb (RFC 0009, "Status").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RequestTransition {
    /// `open` to `accepted`, by the receiving side.
    Accept,
    /// `open` or `accepted` to `declined`, by the receiving side, with a reason.
    Decline,
    /// `accepted` to `done`, by the receiving side.
    Done,
    /// `declined` or `done` to `open`, by the requesting side, with a reason.
    Reopen,
}

impl RequestTransition {
    /// Every transition, in the order of `nxs request`'s verbs.
    pub const ALL: [RequestTransition; 4] = [
        RequestTransition::Accept,
        RequestTransition::Decline,
        RequestTransition::Done,
        RequestTransition::Reopen,
    ];

    /// The transition's verb, as `nxs request` names it.
    pub fn as_str(self) -> &'static str {
        match self {
            RequestTransition::Accept => "accept",
            RequestTransition::Decline => "decline",
            RequestTransition::Done => "done",
            RequestTransition::Reopen => "reopen",
        }
    }

    /// The status the transition writes from `status`, or `None` when the table has no row for
    /// the pair.
    pub fn from_status(self, status: RequestStatus) -> Option<RequestStatus> {
        use RequestStatus::{Accepted, Declined, Done, Open};
        match (status, self) {
            (Open, RequestTransition::Accept) => Some(Accepted),
            (Open | Accepted, RequestTransition::Decline) => Some(Declined),
            (Accepted, RequestTransition::Done) => Some(Done),
            (Declined | Done, RequestTransition::Reopen) => Some(Open),
            _ => None,
        }
    }

    /// Whether the receiving side takes the transition; the requesting side takes the others.
    pub fn by_receiving_side(self) -> bool {
        !matches!(self, RequestTransition::Reopen)
    }

    /// Whether the transition needs a reason (RFC 0009: `decline` and `reopen`).
    pub fn needs_reason(self) -> bool {
        matches!(self, RequestTransition::Decline | RequestTransition::Reopen)
    }
}

impl fmt::Display for RequestTransition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Takes `transition` on the request `request` names, by key or object id, as the repository
/// `own`, with `text` as the reason or the comment; returns the request as `show` gives it.
pub async fn transition_request(
    opened: &Opened,
    own: &Repository,
    request: &str,
    transition: RequestTransition,
    text: Option<&str>,
) -> Result<RequestDetail, RequestError> {
    let text = text.unwrap_or_default();
    if transition.needs_reason() && text.trim().is_empty() {
        return Err(RequestError::Missing { field: "reason" });
    }
    let group = Group::of(opened).await?;
    group.refuse_left(own)?;
    let id = resolve(opened, &group, request).await?;
    let current = detail(opened, &group, own, id).await?.request;
    let side = if transition.by_receiving_side() {
        &current.to
    } else {
        &current.from
    };
    let refused = |by_side| RequestError::TransitionNotAllowed {
        request: current.key.clone(),
        status: current.status,
        transition,
        by_side,
    };
    let next = transition
        .from_status(current.status)
        .ok_or_else(|| refused(false))?;
    if side.space != own.space {
        return Err(refused(true));
    }
    let me = group.me().await?.to_string();
    let (status_at, at) = time::now_and_micros();
    opened
        .write(&group.id, |w| {
            w.update(
                REQUESTS,
                id,
                [
                    ("status", Value::from(next.as_str())),
                    ("statusAt", Value::from(status_at.as_str())),
                ],
            )?;
            w.create(
                COMMENTS,
                [
                    ("request", Value::from(id)),
                    ("kind", Value::from("status")),
                    ("status", Value::from(next.as_str())),
                    ("body", Value::from(text)),
                    ("author", Value::from(me.as_str())),
                    ("at", Value::from(at.as_str())),
                ],
            )
            .map(drop)
        })
        .await?;
    detail(opened, &group, own, id).await
}
