//! Replying to an entry and changing it (RFC 0014, "The reply", "Who may read and write what",
//! "Commands"): each checks first, by [`rule`](super::rule), and then writes one change of the
//! coordination space, so a refusal writes nothing.
//!
//! **A reply** is one `boardReply` of kind `reply`, with `side` from the member's kind: `person`
//! for a person's device, `pm` for a pm. **A change** of state or priority writes the entry's
//! field with who and when, and a `boardReply` of kind `state` whose body is the new value, and
//! the reason after a colon when one was given: `done: Answered`, `P0`. Done and close take an
//! open entry, reopen a done one; a priority moves on an entry of any state. Close and reopen
//! need a reason.
//!
//! Every write refreshes the entry's snapshots in the same change (RFC 0014, "Snapshots"). A
//! thread item is never changed or deleted.

use nocentraldb::{ObjectId, Reference, Value};

use super::post::check_priority;
use super::read::{detail, entry_object, resolve, text, REPLIES};
use super::rule::rule;
use super::side::Board;
use super::snapshot::{self, goal_in};
use super::{BoardAction, BoardChange, BoardDetail, BoardError, EntryKind, EntryState, Side};
use crate::coordination_keys::ENTRIES;
use crate::members::MemberKind;
use crate::opened::Opened;
use crate::requests::Repository;
use crate::tickets::time;

/// Writes the reply `body` into the thread of the entry `entry`, by key or object id, as the
/// repository `own` when the member acts for one.
pub async fn reply(
    opened: &Opened,
    own: Option<&Repository>,
    entry: &str,
    body: &str,
) -> Result<BoardDetail, BoardError> {
    if body.trim().is_empty() {
        return Err(BoardError::Missing { field: "body" });
    }
    let board = Board::of(opened).await?;
    let id = resolve(opened, &board, entry).await?;
    let target = Target::of(opened, &board, id, own).await?;
    let (me, member) = board.me()?;
    rule(BoardAction::Reply, member, target.kind, target.own)?;
    let snapshot = target.snapshot(opened, &board).await?;
    let at = time::now_micros();
    opened
        .write(&board.id, |w| {
            if !snapshot.is_empty() {
                w.update(ENTRIES, id, snapshot)?;
            }
            w.create(REPLIES, item(id, "reply", body, side(member), &me, &at))
                .map(drop)
        })
        .await?;
    detail(opened, &board, id).await
}

/// Takes `change` on the entry `entry`, by key or object id, as the repository `own` when the
/// member acts for one; returns the entry as `show` gives it.
pub async fn change(
    opened: &Opened,
    own: Option<&Repository>,
    entry: &str,
    change: BoardChange,
) -> Result<BoardDetail, BoardError> {
    match &change {
        BoardChange::Reopen { reason } | BoardChange::Close { reason }
            if reason.trim().is_empty() =>
        {
            return Err(BoardError::Missing { field: "reason" })
        }
        BoardChange::Priority { priority, .. } => check_priority(*priority)?,
        BoardChange::Done { .. } | BoardChange::Reopen { .. } | BoardChange::Close { .. } => {}
    }
    let board = Board::of(opened).await?;
    let id = resolve(opened, &board, entry).await?;
    let target = Target::of(opened, &board, id, own).await?;
    let (me, member) = board.me()?;
    rule(change.action(), member, target.kind, target.own)?;
    let next = match (&change, target.state) {
        (BoardChange::Done { .. }, EntryState::Open) => Some(EntryState::Done),
        (BoardChange::Close { .. }, EntryState::Open) => Some(EntryState::Closed),
        (BoardChange::Reopen { .. }, EntryState::Done) => Some(EntryState::Open),
        (BoardChange::Priority { .. }, _) => None,
        (_, state) => {
            return Err(BoardError::TransitionNotAllowed {
                entry: target.key,
                state,
                change: change.as_str(),
            })
        }
    };
    let (value, reason) = match &change {
        BoardChange::Done { comment } => (EntryState::Done.as_str().to_owned(), comment.clone()),
        BoardChange::Reopen { reason } => {
            (EntryState::Open.as_str().to_owned(), Some(reason.clone()))
        }
        BoardChange::Close { reason } => {
            (EntryState::Closed.as_str().to_owned(), Some(reason.clone()))
        }
        BoardChange::Priority { priority, reason } => (format!("P{priority}"), reason.clone()),
    };
    let body = match reason.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
        Some(reason) => format!("{value}: {reason}"),
        None => value,
    };
    let mut values = target.snapshot(opened, &board).await?;
    let (stamp, at) = time::now_and_micros();
    match (&change, next) {
        (BoardChange::Priority { priority, .. }, _) => {
            values.push(("priority", Value::from(*priority)));
            values.push(("priorityBy", Value::from(me.as_str())));
        }
        (_, Some(next)) => {
            values.push(("state", Value::from(next.as_str())));
            values.push(("stateAt", Value::from(stamp.as_str())));
            values.push(("stateBy", Value::from(me.as_str())));
        }
        (_, None) => {}
    }
    opened
        .write(&board.id, |w| {
            w.update(ENTRIES, id, values)?;
            let mut record = item(id, "state", &body, side(member), &me, &at);
            match (&change, next) {
                (BoardChange::Priority { priority, .. }, _) => {
                    record.push(("priority", Value::from(*priority)))
                }
                (_, Some(next)) => record.push(("state", Value::from(next.as_str()))),
                (_, None) => {}
            }
            w.create(REPLIES, record).map(drop)
        })
        .await?;
    detail(opened, &board, id).await
}

/// The side a member of `kind` writes on.
fn side(kind: MemberKind) -> Side {
    match kind {
        MemberKind::Device => Side::Person,
        MemberKind::Agent | MemberKind::SubAgent => Side::Pm,
    }
}

/// A thread item's fields.
fn item<'a>(
    entry: ObjectId,
    kind: &'a str,
    body: &'a str,
    side: Side,
    author: &'a str,
    at: &'a str,
) -> Vec<(&'static str, Value)> {
    vec![
        ("entry", Value::from(entry)),
        ("kind", Value::from(kind)),
        ("body", Value::from(body)),
        ("side", Value::from(side.as_str())),
        ("author", Value::from(author)),
        ("at", Value::from(at)),
    ]
}

/// The entry a reply or a change targets, as the rule needs it.
struct Target {
    key: String,
    kind: EntryKind,
    state: EntryState,
    /// Whether the member acts for the entry's posting repository.
    own: bool,
    ticket: Option<Reference>,
    goal: Option<Reference>,
}

impl Target {
    async fn of(
        opened: &Opened,
        board: &Board<'_>,
        id: ObjectId,
        own: Option<&Repository>,
    ) -> Result<Target, BoardError> {
        let object = entry_object(opened, board, id).await?;
        let repository = object.get::<ObjectId>("repository")?;
        Ok(Target {
            key: text(&object, "key")?.unwrap_or_default(),
            kind: text(&object, "kind")?
                .and_then(|k| EntryKind::parse(&k))
                .unwrap_or(EntryKind::Other),
            state: text(&object, "state")?
                .and_then(|s| EntryState::parse(&s))
                .unwrap_or(EntryState::Open),
            own: own.is_some_and(|own| {
                repository.is_some_and(|r| board.records_of(&own.space).contains(&r))
            }),
            ticket: object.get::<Reference>("ticketRef")?,
            goal: object.get::<Reference>("goalRef")?,
        })
    }

    async fn snapshot(
        &self,
        opened: &Opened,
        board: &Board<'_>,
    ) -> Result<Vec<(&'static str, Value)>, BoardError> {
        snapshot::values(
            opened,
            &board.id,
            self.ticket,
            goal_in(&board.id, self.goal),
        )
        .await
    }
}
