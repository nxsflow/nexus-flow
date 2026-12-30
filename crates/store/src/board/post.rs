//! Posting an entry (RFC 0014, "The entry", "Snapshots", `nxs needs-owner post`): the post is
//! checked first, then one object of the coordination space is written through the store's one
//! write path, so a refusal writes nothing.
//!
//! **The kind** follows from the post: `pr` with or without a ticket, a `ticket` alone, or a `url`
//! alone. **The ticket**, when `nxs` resolves its key in the posting repository's space, is named
//! by `ticketRef`, its key and priority copied; when the ticket ranks by a goal in focus and the
//! post names none, the entry serves that goal. A ticket `nxs` cannot resolve, one of another
//! tracker in the interim, is stored as its key with the priority the post gives, and the post
//! must name a goal or none (`goal_required`). **The goal** is named by `goalRef` and copied.
//!
//! The entry is written `open`, with the key minted in the coordination space's numbering, and
//! `createdBy` the member the database runs as. A pm posts for the repository it runs in.

use nocentraldb::{ObjectId, Reference, Value};

use super::read::detail;
use super::rule::rule;
use super::side::Board;
use super::snapshot;
use super::{BoardAction, BoardDetail, BoardError, BoardPost, EntryKind, EntryState, GoalChoice};
use crate::coordination_keys::{self, ENTRIES, GOALS};
use crate::opened::Opened;
use crate::requests::{Repository, RequestError};
use crate::tickets::keys::KeyError;
use crate::tickets::time;
use crate::tickets::{self, TicketError};

/// Checks `post` and writes it, as the repository `own` posts it; returns it as `show` gives it.
pub async fn post(
    opened: &Opened,
    own: &Repository,
    post: BoardPost,
) -> Result<BoardDetail, BoardError> {
    let kind = kind_of(&post)?;
    check_line("summary", &post.summary)?;
    check_priority(post.priority)?;
    if let Some(priority) = post.ticket_priority {
        check_priority(priority)?;
    }
    let board = Board::of(opened).await?;
    let (me, member) = board.me()?;
    rule(BoardAction::Post, member, kind, true)?;
    let record = *board
        .records_of(&own.space)
        .first()
        .ok_or_else(|| RequestError::NotInGroup {
            space: own.space.clone(),
        })?;
    let ticket = match post.ticket.as_deref() {
        Some(key) => Some(resolve_ticket(opened, key).await?),
        None => None,
    };
    let goal = match &post.goal {
        GoalChoice::Goal(text) => Some(goal(opened, &board, text).await?),
        GoalChoice::NoGoal => None,
        GoalChoice::Unset => match &ticket {
            Some(Ticket::Resolved { goal, .. }) => *goal,
            Some(Ticket::Unresolved) => return Err(BoardError::GoalRequired),
            None => None,
        },
    };
    let ticket_ref = match &ticket {
        Some(Ticket::Resolved { reference, .. }) => Some(*reference),
        _ => None,
    };
    let snapshot = snapshot::values(opened, &board.id, ticket_ref, goal).await?;
    let key = coordination_keys::mint(opened, &board.id)
        .await?
        .to_string();
    let now = time::now();
    let mut values = vec![
        ("key", Value::from(key.as_str())),
        ("kind", Value::from(kind.as_str())),
        ("repository", Value::from(record)),
        ("summary", Value::from(post.summary.as_str())),
        ("priority", Value::from(post.priority)),
        ("state", Value::from(EntryState::Open.as_str())),
        ("createdAt", Value::from(now.as_str())),
        ("createdBy", Value::from(me.as_str())),
    ];
    if let Some(pr) = post.pr {
        values.push(("pr", Value::from(pr)));
    }
    if let Some(reference) = ticket_ref {
        values.push(("ticketRef", Value::from(reference)));
    } else if let Some(key) = &post.ticket {
        values.push(("ticket", Value::from(key.as_str())));
        if let Some(priority) = post.ticket_priority {
            values.push(("ticketPriority", Value::from(priority)));
        }
    }
    if let Some(goal) = goal {
        values.push(("goalRef", Value::from(Reference::new(board.id.0, goal))));
    }
    for (field, value) in [("url", &post.url), ("chat", &post.chat)] {
        if let Some(value) = value.as_deref() {
            values.push((field, Value::from(value)));
        }
    }
    values.extend(snapshot);
    let mut created = None;
    opened
        .write(&board.id, |w| {
            created = Some(w.create(ENTRIES, values)?);
            Ok(())
        })
        .await?;
    let id = created.expect("the entry is created in the change");
    detail(opened, &board, id).await
}

/// The kind a post names.
fn kind_of(post: &BoardPost) -> Result<EntryKind, BoardError> {
    match (post.pr, &post.ticket, &post.url) {
        (Some(_), _, Some(_)) | (None, Some(_), Some(_)) => Err(BoardError::KindAmbiguous),
        (Some(pr), _, None) if pr < 1 => Err(BoardError::PrInvalid { pr }),
        (Some(_), _, None) => Ok(EntryKind::Pr),
        (None, Some(_), None) => Ok(EntryKind::Ticket),
        (None, None, Some(url)) if url.trim().is_empty() => {
            Err(BoardError::Missing { field: "url" })
        }
        (None, None, Some(_)) => Ok(EntryKind::Other),
        (None, None, None) => Err(BoardError::KindMissing),
    }
}

/// The text is one line and not blank.
pub(super) fn check_line(field: &'static str, text: &str) -> Result<(), BoardError> {
    if text.trim().is_empty() {
        return Err(BoardError::Missing { field });
    }
    if text.contains(['\n', '\r']) {
        return Err(BoardError::NotOneLine { field });
    }
    Ok(())
}

/// A priority is 0 (`P0`) to 4 (`P4`).
pub(super) fn check_priority(priority: i64) -> Result<(), BoardError> {
    if (0..=4).contains(&priority) {
        Ok(())
    } else {
        Err(BoardError::PriorityInvalid { priority })
    }
}

/// A ticket a post names, as `nxs` resolved it.
enum Ticket {
    /// A ticket of the posting repository's space, with the goal in focus it ranks by.
    Resolved {
        reference: Reference,
        goal: Option<ObjectId>,
    },
    /// A key `nxs` cannot resolve, such as one of another tracker.
    Unresolved,
}

/// The ticket `key` names in the repository space of `opened`.
async fn resolve_ticket(opened: &Opened, key: &str) -> Result<Ticket, BoardError> {
    let ticket = match tickets::show(opened, key).await {
        Ok(ticket) => ticket,
        Err(
            TicketError::Key(KeyError::KeyNotFound { .. })
            | TicketError::NotHeld { .. }
            | TicketError::NotATicketSpace { .. },
        ) => return Ok(Ticket::Unresolved),
        Err(e) => return Err(e.into()),
    };
    let space = opened
        .spaces()
        .iter()
        .find(|(id, held)| {
            held.is_some() && opened.kind(id) == Some(crate::space_kind::SpaceKind::Repository)
        })
        .map(|(id, _)| *id)
        .ok_or(BoardError::Database {
            message: "the ticket's space is not held".to_owned(),
        })?;
    let id: ObjectId = ticket.id.parse().map_err(|_| BoardError::Database {
        message: format!("the ticket id {} is not an object id", ticket.id),
    })?;
    let goal = ticket
        .derived
        .focus_goal
        .and_then(|g| g.id.parse::<ObjectId>().ok());
    Ok(Ticket::Resolved {
        reference: Reference::new(space.0, id),
        goal,
    })
}

/// The object id of the goal `text` names, by key or object id, in the coordination space.
async fn goal(opened: &Opened, board: &Board<'_>, text: &str) -> Result<ObjectId, BoardError> {
    let not_found = || BoardError::GoalNotFound {
        goal: text.to_owned(),
    };
    match coordination_keys::resolve(opened, &board.id, text).await {
        Ok(keyed) if keyed.collection == GOALS => Ok(keyed.id),
        Ok(_) | Err(KeyError::KeyNotFound { .. }) => Err(not_found()),
        Err(e) => Err(e.into()),
    }
}
