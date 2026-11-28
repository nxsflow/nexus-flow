//! Reading one ticket as `nxs ticket show` prints it (RFC 0002, "Commands, JSON and the seam").
//! Every field the record has is filled from the stored ticket, its work links from theirs and
//! its notes oldest first; `done` and `on_main`, the ticket's, its work links' and its
//! dependencies', are derived on read (RFC 0002, "Derived state"). The rest of the derived state,
//! the reverse edges and references read `None` or empty until the tickets that compute and write
//! them land.

use std::cmp::Ordering;

use nocentraldb::{Object, ObjectId, Value};

use super::create::repository;
use super::keys::{self, shown, Key, BY_KEY, TICKETS};
use super::notes;
use super::work;
use super::{Derived, Edge, Holder, Ticket, TicketError, WorkLink};
use crate::derived::on_main::Main;
use crate::id::SpaceId;
use crate::members::{self, OWNER};
use crate::opened::Opened;

/// The ticket of the repository space of `opened` that `text` names, by key or object id.
pub async fn show(opened: &Opened, text: &str) -> Result<Ticket, TicketError> {
    let (space, _) = repository(opened)?;
    let id = keys::resolve(opened, &space, text).await?;
    read(opened, &space, id).await
}

/// The ticket `id` of the open space `space`, as `show` prints it.
pub(super) async fn read(
    opened: &Opened,
    space: &SpaceId,
    id: ObjectId,
) -> Result<Ticket, TicketError> {
    let object = opened
        .get(space, TICKETS, id)
        .await?
        .ok_or_else(|| TicketError::Database {
            message: format!("the ticket {id} is not in the local copy"),
        })?;
    let main = Main::of(opened);
    let parent = match object.get::<ObjectId>("parent")? {
        Some(parent) => linked(opened, space, parent).await?.map(|(key, _)| key),
        None => None,
    };
    let mut deps = Vec::new();
    for dep in links(&object, "dependsOn")? {
        if let Some((key, dep)) = linked(opened, space, dep).await? {
            let (done, on_main, _) = derive(opened, space, &dep, &main).await?;
            deps.push(Edge {
                key,
                status: text(&dep, "status")?.unwrap_or_default(),
                done: Some(done),
                on_main,
            });
        }
    }
    deps.sort_by(|a, b| by_key(&a.key, &b.key));
    let mut children = Vec::new();
    for child in opened
        .find(space, TICKETS, BY_PARENT, vec![Value::from(id)])
        .await?
    {
        children.push(shown_key(opened, space, &child).await?);
    }
    children.sort_by(|a, b| by_key(a, b));
    let contributes_to = linked_keys(opened, space, &object, "contributesTo").await?;
    let mentions = linked_keys(opened, space, &object, "mentions").await?;
    let assignee = match text(&object, "assignee")? {
        Some(assignee) => Some(holder(opened, &assignee).await?),
        None => None,
    };
    let key = shown_key(opened, space, &object).await?;
    let (done, on_main, work) = derive(opened, space, &object, &main).await?;
    let text = |field| text(&object, field);
    Ok(Ticket {
        id: id.to_string(),
        key,
        kind: text("type")?.unwrap_or_default(),
        title: text("title")?.unwrap_or_default(),
        status: text("status")?.unwrap_or_default(),
        resolution: text("resolution")?,
        priority: object.get::<i64>("priority")?,
        assignee,
        parent,
        labels: strings(&object, "labels")?,
        due: text("due")?,
        defer_until: text("deferUntil")?,
        created_at: text("createdAt")?,
        updated_at: text("updatedAt")?,
        closed_at: text("closedAt")?,
        archived_at: text("archivedAt")?,
        request: None,
        derived: Derived {
            done: Some(done),
            on_main,
            ..Derived::default()
        },
        description: text("description")?.unwrap_or_default(),
        design: text("design")?.unwrap_or_default(),
        completion_criterion: text("completionCriterion")?.unwrap_or_default(),
        closing_comment: text("closingComment")?,
        replaced_by: None,
        replaces: Vec::new(),
        deps,
        dependents: Vec::new(),
        children,
        contributes_to,
        mentions,
        mentioned_by: Vec::new(),
        notes: notes::list(opened, space, id).await?,
        work,
        references: Vec::new(),
    })
}

/// The index of the tickets by their parent epic.
const BY_PARENT: &str = "byParent";

/// The holder `assignee` names (RFC 0002, "Who holds a ticket"): a member with the role its
/// record gives it, a person, `owner` when a member of the person's account holds the role
/// `owner`, or text as the move from v1 wrote it.
async fn holder(opened: &Opened, assignee: &str) -> Result<Holder, TicketError> {
    let members = members::list(opened).await?;
    let (kind, id, role) = if let Some(id) = assignee.strip_prefix("member:") {
        let role = members
            .iter()
            .find(|m| m.member == id)
            .and_then(|m| m.role.clone());
        ("member", id, role)
    } else if let Some(id) = assignee.strip_prefix("account:") {
        let owner = members
            .iter()
            .any(|m| m.account == id && m.role.as_deref() == Some(OWNER));
        ("person", id, owner.then(|| OWNER.to_owned()))
    } else {
        ("text", assignee, None)
    };
    Ok(Holder {
        kind: kind.to_owned(),
        id: id.to_owned(),
        role,
    })
}

/// The key, as `nxs` shows it, and the stored ticket `id` a link names; `None` when the local
/// copy does not hold it.
async fn linked(
    opened: &Opened,
    space: &SpaceId,
    id: ObjectId,
) -> Result<Option<(String, Object)>, TicketError> {
    let Some(object) = opened.get(space, TICKETS, id).await? else {
        return Ok(None);
    };
    let key = shown_key(opened, space, &object).await?;
    Ok(Some((key, object)))
}

/// Whether the ticket `id` of the open space `space` is on main as `main` reads it, by the rule
/// `show` derives it with; `false` when the local copy does not hold it.
pub(crate) async fn on_main(
    opened: &Opened,
    space: &SpaceId,
    id: ObjectId,
    main: &Main,
) -> Result<Option<bool>, TicketError> {
    match opened.get(space, TICKETS, id).await? {
        Some(object) => Ok(derive(opened, space, &object, main).await?.1),
        None => Ok(main.known().then_some(false)),
    }
}

/// Whether the stored ticket `object` is done, whether it is on main as `main` reads it, and its
/// work links, each with its own `on_main`.
async fn derive(
    opened: &Opened,
    space: &SpaceId,
    object: &Object,
    main: &Main,
) -> Result<(bool, Option<bool>, Vec<WorkLink>), TicketError> {
    let done = text(object, "status")?.as_deref() == Some("closed")
        && text(object, "resolution")?.as_deref() == Some("done");
    let mut work = work::links(opened, space, object.id()).await?;
    let key = text(object, "key")?.unwrap_or_default();
    let on_main = main.ticket(&key, done, &mut work);
    Ok((done, on_main, work))
}

/// The keys, as `nxs` shows them and in key order, of the tickets the many links `field` of
/// `object` name that the local copy holds.
async fn linked_keys(
    opened: &Opened,
    space: &SpaceId,
    object: &Object,
    field: &str,
) -> Result<Vec<String>, TicketError> {
    let mut list = Vec::new();
    for id in links(object, field)? {
        if let Some((key, _)) = linked(opened, space, id).await? {
            list.push(key);
        }
    }
    list.sort_by(|a, b| by_key(a, b));
    Ok(list)
}

/// The key of the ticket `object` as `nxs` shows it: with `~` and the first digits of its object
/// id when another ticket of the space holds the same key.
async fn shown_key(
    opened: &Opened,
    space: &SpaceId,
    object: &Object,
) -> Result<String, TicketError> {
    let key = text(object, "key")?.unwrap_or_default();
    let mut holders: Vec<(String, ObjectId)> = opened
        .find(space, TICKETS, BY_KEY, vec![Value::from(key.as_str())])
        .await?
        .iter()
        .map(|t| (key.clone(), t.id()))
        .collect();
    if !holders.iter().any(|(_, id)| *id == object.id()) {
        holders.push((key.clone(), object.id()));
    }
    let at = holders
        .iter()
        .position(|(_, id)| *id == object.id())
        .expect("the ticket is among the holders");
    Ok(shown(&holders).swap_remove(at))
}

/// Keys in key order: by tag, then by number, then as text; a text that is no key after every
/// key.
pub(super) fn by_key(a: &str, b: &str) -> Ordering {
    let parse = |text: &str| text.split('~').next().and_then(|k| k.parse::<Key>().ok());
    match (parse(a), parse(b)) {
        (Some(x), Some(y)) => x.cmp(&y).then_with(|| a.cmp(b)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => a.cmp(b),
    }
}

/// The object ids of the many links `field`.
fn links(object: &Object, field: &str) -> Result<Vec<ObjectId>, TicketError> {
    let mut list = Vec::new();
    for value in object.get::<&[Value]>(field)?.unwrap_or_default() {
        list.push(ObjectId::try_from(value)?);
    }
    Ok(list)
}

fn text(object: &Object, field: &str) -> Result<Option<String>, TicketError> {
    Ok(object.get::<&str>(field)?.map(str::to_owned))
}

/// The elements of the set `field`, in byte order.
fn strings(object: &Object, field: &str) -> Result<Vec<String>, TicketError> {
    let mut list = Vec::new();
    for value in object.get::<&[Value]>(field)?.unwrap_or_default() {
        list.push(<&str>::try_from(value)?.to_owned());
    }
    list.sort();
    Ok(list)
}
