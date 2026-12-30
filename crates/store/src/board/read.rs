//! Reading the board as the local copy holds it (RFC 0014, "Whether an entry is shown", "The
//! order", "How long an entry waits", "Commands").
//!
//! **An entry as a reader sees it.** [`entry_of`] reads an entry's fields and derives the rest: the
//! ticket's key and priority and the goal's fields from their sources when the reader holds the
//! spaces they live in, from the entry's snapshot otherwise; whose turn it is and since when it
//! waits, from its thread; and its link. In the board's first step no entry is held: every open
//! entry with the owner's turn is shown, `held` is `None`, and no entry has a head.
//!
//! **The order.** [`order`] puts first the entries whose goal is in focus in the coordination
//! space, by the goal's place; then those whose goal is in focus in a repository's own space, by
//! its place and then the repository's name; then the others. Within that, the ticket's
//! priority, `P0` first and unset last; the entry's own priority; `createdAt`, oldest first; then
//! the key.

use std::cmp::Ordering;

use nocentraldb::{Object, ObjectId, Reference, Value};

use super::side::Board;
use super::{
    BoardDetail, BoardEntry, BoardError, BoardFilter, BoardReply, EntryGoal, EntryKind, EntryState,
    GoalSource, GoalSpace, ReplyKind, Side, Turn,
};
use crate::coordination_keys::{self, ENTRIES, GOALS};
use crate::goals::focus_order;
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::origin;
use crate::requests::Repository;
use crate::space_kind::SpaceKind;
use crate::tickets::keys::{Key, KeyError, TICKETS};

/// The collection of the thread items.
pub(super) const REPLIES: &str = "boardReply";

/// The index of an entry's thread, in order.
const BY_ENTRY: &str = "byEntry";

/// The index of the entries by state, oldest first.
const BY_STATE: &str = "byState";

/// The index of the entries of one state that name one ticket of one repository.
const BY_TICKET: &str = "byTicket";

/// The entries `filter` names, in the board's order, as the repository `own` sees them.
pub async fn list(
    opened: &Opened,
    own: Option<&Repository>,
    filter: &BoardFilter,
) -> Result<Vec<BoardEntry>, BoardError> {
    let board = Board::of(opened).await?;
    let states: &[EntryState] = if filter.all {
        &EntryState::ALL
    } else {
        &[EntryState::Open]
    };
    let mut entries = Vec::new();
    for state in states {
        let objects = opened
            .find(
                &board.id,
                ENTRIES,
                BY_STATE,
                vec![Value::from(state.as_str())],
            )
            .await?;
        for object in objects.iter().filter(|o| !o.deleted()) {
            entries.push(entry_of(opened, &board, object).await?);
        }
    }
    let mine = own.filter(|_| filter.mine).map(|r| r.space.clone());
    entries.retain(|e| {
        let listed = filter.all || filter.mine || e.shown || (filter.held && e.held.is_some());
        listed
            && mine
                .as_ref()
                .is_none_or(|space| &e.repository.space == space)
            && filter
                .repository
                .as_ref()
                .is_none_or(|name| &e.repository.name == name)
    });
    if filter.mine && own.is_none() {
        entries.clear();
    }
    entries.sort_by(order);
    Ok(entries)
}

/// The open entries that name the ticket `ticket` of the repository named `repository`, in the
/// board's order: a ticket card (RFC 0014, "The browser package").
pub async fn for_ticket(
    opened: &Opened,
    repository: &str,
    ticket: &str,
) -> Result<Vec<BoardEntry>, BoardError> {
    let board = Board::of(opened).await?;
    let mut entries = Vec::new();
    for record in board
        .records
        .iter()
        .filter(|r| r.repository.name == repository)
    {
        let equal = vec![
            Value::from(record.id),
            Value::from(ticket),
            Value::from(EntryState::Open.as_str()),
        ];
        for object in opened.find(&board.id, ENTRIES, BY_TICKET, equal).await? {
            if !object.deleted() {
                entries.push(entry_of(opened, &board, &object).await?);
            }
        }
    }
    entries.sort_by(order);
    Ok(entries)
}

/// The entry `text` names, by key or object id, with its thread.
pub async fn show(opened: &Opened, text: &str) -> Result<BoardDetail, BoardError> {
    let board = Board::of(opened).await?;
    let id = resolve(opened, &board, text).await?;
    detail(opened, &board, id).await
}

/// The object id of the entry `text` names in the coordination space of `board`.
pub(super) async fn resolve(
    opened: &Opened,
    board: &Board<'_>,
    text: &str,
) -> Result<ObjectId, BoardError> {
    let not_found = || BoardError::EntryNotFound {
        entry: text.to_owned(),
    };
    match coordination_keys::resolve(opened, &board.id, text).await {
        Ok(keyed) if keyed.collection == ENTRIES => Ok(keyed.id),
        Ok(_) | Err(KeyError::KeyNotFound { .. }) => Err(not_found()),
        Err(e) => Err(e.into()),
    }
}

/// The entry `id`, with its thread.
pub(super) async fn detail(
    opened: &Opened,
    board: &Board<'_>,
    id: ObjectId,
) -> Result<BoardDetail, BoardError> {
    let object = entry_object(opened, board, id).await?;
    Ok(BoardDetail {
        entry: entry_of(opened, board, &object).await?,
        thread: thread(opened, board, id).await?,
    })
}

/// The object of the entry `id`.
pub(super) async fn entry_object(
    opened: &Opened,
    board: &Board<'_>,
    id: ObjectId,
) -> Result<Object, BoardError> {
    opened
        .get(&board.id, ENTRIES, id)
        .await?
        .filter(|o| !o.deleted())
        .ok_or_else(|| BoardError::EntryNotFound {
            entry: id.to_string(),
        })
}

/// The thread of the entry `id`, by `at`, then object id.
pub(super) async fn thread(
    opened: &Opened,
    board: &Board<'_>,
    id: ObjectId,
) -> Result<Vec<BoardReply>, BoardError> {
    let objects = opened
        .find(&board.id, REPLIES, BY_ENTRY, vec![Value::from(id)])
        .await?;
    let mut replies = Vec::new();
    for object in objects.iter().filter(|o| !o.deleted()) {
        replies.push(reply_of(opened, board, object).await?);
    }
    replies.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.id.cmp(&b.id)));
    Ok(replies)
}

/// The thread item `object`.
pub(super) async fn reply_of(
    opened: &Opened,
    board: &Board<'_>,
    object: &Object,
) -> Result<BoardReply, BoardError> {
    let author = text(object, "author")?.unwrap_or_default();
    Ok(BoardReply {
        id: object.id().to_string(),
        kind: match text(object, "kind")?.as_deref() {
            Some("state") => ReplyKind::State,
            _ => ReplyKind::Reply,
        },
        body: text(object, "body")?.unwrap_or_default(),
        side: match text(object, "side")?.as_deref() {
            Some("pm") => Side::Pm,
            _ => Side::Person,
        },
        author: board.person(opened, &author).await,
        at: text(object, "at")?.unwrap_or_default(),
        state: text(object, "state")?
            .as_deref()
            .and_then(EntryState::parse),
        priority: object.get::<i64>("priority")?,
    })
}

/// The entry `object` as a reader sees it.
pub(super) async fn entry_of(
    opened: &Opened,
    board: &Board<'_>,
    object: &Object,
) -> Result<BoardEntry, BoardError> {
    let id = object.id();
    let repository = board.repository(object.get::<ObjectId>("repository")?);
    let kind = text(object, "kind")?
        .and_then(|k| EntryKind::parse(&k))
        .unwrap_or(EntryKind::Other);
    let state = text(object, "state")?
        .and_then(|s| EntryState::parse(&s))
        .unwrap_or(EntryState::Open);
    let created_at = text(object, "createdAt")?.unwrap_or_default();
    let (ticket, ticket_priority, ticket_resolved) = ticket_of(opened, object).await?;
    let goal = goal_of(opened, board, object).await?;
    let thread = thread(opened, board, id).await?;
    let replies: Vec<&BoardReply> = thread
        .iter()
        .filter(|r| r.kind == ReplyKind::Reply)
        .collect();
    let turn = (state == EntryState::Open).then(|| match replies.last() {
        Some(reply) if reply.side == Side::Person => Turn::Pm,
        _ => Turn::Owner,
    });
    let waiting_since = (turn == Some(Turn::Owner)).then(|| {
        replies
            .iter()
            .rev()
            .find(|r| r.side == Side::Pm)
            .map_or(created_at.clone(), |r| r.at.clone())
    });
    let pr = object.get::<i64>("pr")?;
    let head = text(object, "head")?;
    let first_head = text(object, "firstHead")?;
    let link = match kind {
        EntryKind::Pr => pr_link(opened, &repository, pr).await?,
        EntryKind::Ticket if !ticket_resolved => ticket
            .as_deref()
            .and_then(|t| ticket_link(repository.ticket_link.as_deref(), t)),
        EntryKind::Ticket | EntryKind::Other => None,
    };
    let created_by = text(object, "createdBy")?.unwrap_or_default();
    let state_by = match text(object, "stateBy")? {
        Some(by) => Some(board.person(opened, &by).await),
        None => None,
    };
    let key = text(object, "key")?.unwrap_or_default();
    Ok(BoardEntry {
        id: id.to_string(),
        key: key.clone(),
        kind,
        repository,
        pr,
        changed: head.is_some() && first_head.is_some() && head != first_head,
        head,
        first_head,
        ticket,
        ticket_priority,
        url: text(object, "url")?,
        link,
        summary: text(object, "summary")?.unwrap_or_default(),
        goal,
        priority: object.get::<i64>("priority")?.unwrap_or(4),
        state,
        shown: turn == Some(Turn::Owner),
        turn,
        held: None,
        code: false,
        expedite: false,
        waiting_since,
        replies: u32::try_from(replies.len()).unwrap_or(u32::MAX),
        chat: text(object, "chat")?,
        created_at,
        created_by: board.person(opened, &created_by).await,
        state_at: text(object, "stateAt")?,
        state_by,
        conflict: false,
        entry_link: entry_link(
            opened.relay().map(|r| r.as_str()),
            &board.id.to_string(),
            &key,
        ),
        space: board.id.to_string(),
    })
}

/// The ticket's key and priority: from the ticket when the reader holds its space, from the
/// snapshot otherwise; and whether the ticket resolved.
async fn ticket_of(
    opened: &Opened,
    object: &Object,
) -> Result<(Option<String>, Option<i64>, bool), BoardError> {
    let snapshot = (
        text(object, "ticket")?,
        object.get::<i64>("ticketPriority")?,
    );
    let Some(reference) = object.get::<Reference>("ticketRef")? else {
        return Ok((snapshot.0, snapshot.1, false));
    };
    let space = SpaceId(reference.space);
    if opened.held(&space) != Some(true) {
        return Ok((snapshot.0, snapshot.1, true));
    }
    match opened.get(&space, TICKETS, reference.id).await? {
        Some(ticket) if !ticket.deleted() => Ok((
            text(&ticket, "key")?.or(snapshot.0),
            ticket.get::<i64>("priority")?,
            true,
        )),
        _ => Ok((snapshot.0, snapshot.1, true)),
    }
}

/// The goal the entry serves: from the goal when the reader holds its space, from the snapshot
/// otherwise; `None` when it serves none.
async fn goal_of(
    opened: &Opened,
    board: &Board<'_>,
    object: &Object,
) -> Result<Option<EntryGoal>, BoardError> {
    if let Some(reference) = object.get::<Reference>("goalRef")? {
        let space = SpaceId(reference.space);
        if space == board.id {
            if let Some(goal) = opened.get(&space, GOALS, reference.id).await? {
                if !goal.deleted() {
                    let focus = focus_order(opened, &space).await?;
                    return Ok(Some(EntryGoal {
                        key: text(&goal, "key")?.unwrap_or_default(),
                        title: text(&goal, "title")?.unwrap_or_default(),
                        position: position(&focus, reference.id),
                        target_date: text(&goal, "targetDate")?,
                        space: GoalSpace::Coordination,
                        source: GoalSource::Ref,
                    }));
                }
            }
        }
    }
    let Some(key) = text(object, "goalKey")? else {
        return Ok(None);
    };
    Ok(Some(EntryGoal {
        key,
        title: text(object, "goalTitle")?.unwrap_or_default(),
        position: object
            .get::<i64>("goalPosition")?
            .and_then(|p| u32::try_from(p).ok()),
        target_date: text(object, "goalTargetDate")?,
        space: match text(object, "goalSpace")?.as_deref() {
            Some("repository") => GoalSpace::Repository,
            _ => GoalSpace::Coordination,
        },
        source: GoalSource::Snapshot,
    }))
}

/// The place of the goal `id` among `focus`, `1` first.
pub(super) fn position(focus: &[ObjectId], id: ObjectId) -> Option<u32> {
    focus
        .iter()
        .position(|g| *g == id)
        .and_then(|p| u32::try_from(p + 1).ok())
}

/// The pull request's link, from the repository's origin, when the reader holds its space and
/// its forge is GitHub, whose pull requests live at `/pull/<n>`.
async fn pr_link(
    opened: &Opened,
    repository: &Repository,
    pr: Option<i64>,
) -> Result<Option<String>, BoardError> {
    let Some(pr) = pr else {
        return Ok(None);
    };
    let held = opened.spaces().iter().find(|(id, space)| {
        space.is_some()
            && id.to_string() == repository.space
            && opened.kind(id) == Some(SpaceKind::Repository)
    });
    let Some((_, Some(space))) = held else {
        return Ok(None);
    };
    Ok(origin::read_held(opened, space)
        .await?
        .filter(|o| o.host == "github.com")
        .map(|o| format!("https://{}/{}/{}/pull/{pr}", o.host, o.org, o.repo)))
}

/// The link the repository's ticket link `template` gives the ticket `key`, its `{ticket}`
/// replaced by the key, percent-encoded.
pub(super) fn ticket_link(template: Option<&str>, key: &str) -> Option<String> {
    Some(template?.replace("{ticket}", &percent_encoded(key)))
}

/// The link that opens the entry `key` of the coordination space `space` in the browser interface
/// of the relay `relay`: for manufakt.io's relay of a stage, `sync.<stage host>`, its app at
/// `app.<stage host>`; `None` for any other relay, which has none, and without a relay.
pub fn entry_link(relay: Option<&str>, space: &str, key: &str) -> Option<String> {
    let rest = relay?.strip_prefix("wss://")?;
    let host = rest.split(['/', '?']).next()?;
    let stage = host.strip_prefix("sync.")?;
    if stage != "manufakt.io" && !stage.ends_with(".manufakt.io") {
        return None;
    }
    Some(format!(
        "https://app.{stage}/coordination/{space}?entry={}",
        percent_encoded(key)
    ))
}

/// `text` with every byte but the unreserved characters of RFC 3986 percent-encoded.
fn percent_encoded(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

/// The board's order.
pub(super) fn order(a: &BoardEntry, b: &BoardEntry) -> Ordering {
    let place = |e: &BoardEntry| match &e.goal {
        Some(g) if g.position.is_some() && g.space == GoalSpace::Coordination => {
            (0, g.position, String::new())
        }
        Some(g) if g.position.is_some() => (1, g.position, e.repository.name.clone()),
        _ => (2, None, String::new()),
    };
    let ticket = |e: &BoardEntry| (e.ticket_priority.is_none(), e.ticket_priority);
    b.expedite
        .cmp(&a.expedite)
        .then_with(|| place(a).cmp(&place(b)))
        .then_with(|| ticket(a).cmp(&ticket(b)))
        .then_with(|| a.priority.cmp(&b.priority))
        .then_with(|| a.created_at.cmp(&b.created_at))
        .then_with(|| match (a.key.parse::<Key>(), b.key.parse::<Key>()) {
            (Ok(x), Ok(y)) => x.cmp(&y),
            _ => a.key.cmp(&b.key),
        })
        .then_with(|| a.id.cmp(&b.id))
}

pub(super) fn text(object: &Object, field: &str) -> Result<Option<String>, BoardError> {
    Ok(object.get::<&str>(field)?.map(str::to_owned))
}
