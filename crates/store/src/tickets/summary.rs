//! A ticket as `list` gives it (RFC 0002, "Commands, JSON and the seam"): every field of a ticket
//! in `list`, filled from the stored ticket, and the derived state `done`, `on_main`, `ready`,
//! `blocked`, `deferred` and the flags (RFC 0002, "Derived state"), at a given `now`. `show` builds
//! on it and adds its own fields; `list` and the lanes leave them empty.

use std::cmp::Ordering;

use nocentraldb::{Object, ObjectId, Value};

use super::keys::{shown, Key, BY_KEY, TICKETS};
use super::reading::Reading;
use super::request;
use super::time;
use super::work;
use super::{Derived, Edge, Holder, Ticket, TicketError, WorkLink};
use crate::derived::cycle;
use crate::derived::flags::{self, Flags};
use crate::derived::on_main::Main;
use crate::derived::readiness::{self, Facts, Readiness};
use crate::derived::request_block;
use crate::id::SpaceId;
use crate::members::{Member, OWNER};
use crate::opened::Opened;

/// A ticket as [`summary`] reads it.
pub(super) struct Summary {
    /// The ticket with the fields of `list` and its derived state.
    pub ticket: Ticket,
    /// The tickets it depends on, which `show` adds.
    pub deps: Vec<Edge>,
    /// Its work links, which `show` adds.
    pub work: Vec<WorkLink>,
    /// Whether nothing holds it up: it is open or in progress, not archived, in no cycle, every
    /// dependency resolved, and not deferred at `now`; `None` when that turns on a dependency
    /// whose resolution is not known. For an open ticket it is `ready`; for a claimed one, whether
    /// `next` holds it.
    pub actionable: Option<bool>,
}

/// The stored ticket `object` of the open space `space` with the fields of `list` and its derived
/// state at `now`, seconds after the epoch, with `members` the space's current members; besides
/// it, the tickets it depends on and its work links, which `show` adds and the derivation reads.
/// Each ticket it reads, derives or walks for a cycle is read through `reading`, once per read.
pub(super) async fn summary(
    opened: &Opened,
    space: &SpaceId,
    object: &Object,
    reading: &Reading,
    members: &[Member],
    now: i64,
) -> Result<Summary, TicketError> {
    let parent = match object.get::<ObjectId>("parent")? {
        Some(parent) => reading
            .linked(opened, space, parent)
            .await?
            .map(|(key, _)| key),
        None => None,
    };
    let mut deps = Vec::new();
    let mut resolved = Vec::new();
    for dep in links(object, "dependsOn")? {
        if let Some((key, dep)) = reading.linked(opened, space, dep).await? {
            let (done, on_main, _, _) = reading.derived(opened, space, &dep).await?;
            resolved.push(readiness::resolved(
                dep.deleted(),
                text(&dep, "status")?.as_deref(),
                text(&dep, "resolution")?.as_deref(),
                on_main,
            ));
            deps.push(Edge {
                key,
                status: text(&dep, "status")?.unwrap_or_default(),
                done: Some(done),
                on_main,
            });
        }
    }
    deps.sort_by(|a, b| by_key(&a.key, &b.key));
    let (assignee, gone) = match text(object, "assignee")? {
        Some(assignee) => {
            let (holder, gone) = holder(members, &assignee);
            (Some(holder), gone)
        }
        None => (None, false),
    };
    let status = text(object, "status")?;
    let key = reading.key(opened, space, object).await?;
    let (done, on_main, work, state_at) = reading.derived(opened, space, object).await?;
    let cycle = cycle::in_cycle(opened, space, object, reading).await?;
    let request = request::of(opened, space, object).await?;
    let waits = request
        .as_ref()
        .is_some_and(|r| request_block::blocks(r.relation.as_deref(), r.status.as_deref()));
    let mut facts = Facts {
        open: status.as_deref() == Some("open"),
        archived: text(object, "archivedAt")?.is_some(),
        cycle,
        deps: &resolved,
        request: waits,
        later: text(object, "deferUntil")?
            .and_then(|until| time::seconds(&until))
            .is_some_and(|until| until > now),
    };
    let readiness = Readiness::of(&facts);
    facts.open |= status.as_deref() == Some("in_progress");
    let actionable = Readiness::of(&facts).ready;
    let text = |field| text(object, field);
    let ticket = Ticket {
        id: object.id().to_string(),
        key,
        kind: text("type")?.unwrap_or_default(),
        title: text("title")?.unwrap_or_default(),
        status: text("status")?.unwrap_or_default(),
        resolution: text("resolution")?,
        priority: object.get::<i64>("priority")?,
        assignee,
        parent,
        labels: strings(object, "labels")?,
        due: text("due")?,
        defer_until: text("deferUntil")?,
        created_at: text("createdAt")?,
        updated_at: text("updatedAt")?,
        closed_at: text("closedAt")?,
        archived_at: text("archivedAt")?,
        request,
        derived: Derived {
            ready: readiness.ready,
            blocked: readiness.blocked,
            deferred: readiness.deferred,
            done: Some(done),
            on_main,
            flags: Flags {
                cycle,
                holder_gone: gone && status.as_deref() == Some("in_progress"),
                pr_closed_unmerged: flags::pr_closed_unmerged(
                    status.as_deref() == Some("closed"),
                    text("closedAt")?.as_deref(),
                    &work,
                    &state_at,
                ),
                waits_for_request: waits,
            }
            .list(),
            ..Derived::default()
        },
        description: String::new(),
        design: String::new(),
        completion_criterion: String::new(),
        closing_comment: None,
        replaced_by: None,
        replaces: Vec::new(),
        deps: Vec::new(),
        dependents: Vec::new(),
        children: Vec::new(),
        contributes_to: Vec::new(),
        mentions: Vec::new(),
        mentioned_by: Vec::new(),
        notes: Vec::new(),
        work: Vec::new(),
        references: Vec::new(),
    };
    Ok(Summary {
        ticket,
        deps,
        work,
        actionable,
    })
}

/// The holder `assignee` names (RFC 0002, "Who holds a ticket"): a member with the role its
/// record gives it, a person, `owner` when a member of the person's account holds the role
/// `owner`, or text as the move from v1 wrote it; and whether it names a member that is not one
/// of `members`, the space's current members.
fn holder(members: &[Member], assignee: &str) -> (Holder, bool) {
    let mut gone = false;
    let (kind, id, role) = if let Some(id) = assignee.strip_prefix("member:") {
        let member = members.iter().find(|m| m.member == id);
        gone = member.is_none();
        ("member", id, member.and_then(|m| m.role.clone()))
    } else if let Some(id) = assignee.strip_prefix("account:") {
        let owner = members
            .iter()
            .any(|m| m.account == id && m.role.as_deref() == Some(OWNER));
        ("person", id, owner.then(|| OWNER.to_owned()))
    } else {
        ("text", assignee, None)
    };
    let holder = Holder {
        kind: kind.to_owned(),
        id: id.to_owned(),
        role,
    };
    (holder, gone)
}

/// The key, as `nxs` shows it, and the stored ticket `id` a link names; `None` when the local
/// copy does not hold it.
pub(super) async fn linked(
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

/// The work links of a ticket and, beside each, its `stateAt`.
pub(super) type Derivation = (bool, Option<bool>, Vec<WorkLink>, Vec<Option<String>>);

/// Whether the stored ticket `object` is done, whether it is on main as `main` reads it, its work
/// links, each with its own `on_main`, and beside each its `stateAt`.
pub(super) async fn derive(
    opened: &Opened,
    space: &SpaceId,
    object: &Object,
    main: &Main,
) -> Result<Derivation, TicketError> {
    let done = text(object, "status")?.as_deref() == Some("closed")
        && text(object, "resolution")?.as_deref() == Some("done");
    let (mut work, state_at) = work::links(opened, space, object.id()).await?;
    let key = text(object, "key")?.unwrap_or_default();
    let v1_id = text(object, "v1Id")?;
    let on_main = main.ticket(&key, v1_id.as_deref(), done, &mut work);
    Ok((done, on_main, work, state_at))
}

/// The key of the ticket `object` as `nxs` shows it: with `~` and the first digits of its object
/// id when another ticket of the space holds the same key.
pub(super) async fn shown_key(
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
pub(super) fn links(object: &Object, field: &str) -> Result<Vec<ObjectId>, TicketError> {
    let mut list = Vec::new();
    for value in object.get::<&[Value]>(field)?.unwrap_or_default() {
        list.push(ObjectId::try_from(value)?);
    }
    Ok(list)
}

pub(super) fn text(object: &Object, field: &str) -> Result<Option<String>, TicketError> {
    Ok(object.get::<&str>(field)?.map(str::to_owned))
}

/// The elements of the set `field`, in byte order.
pub(super) fn strings(object: &Object, field: &str) -> Result<Vec<String>, TicketError> {
    let mut list = Vec::new();
    for value in object.get::<&[Value]>(field)?.unwrap_or_default() {
        list.push(<&str>::try_from(value)?.to_owned());
    }
    list.sort();
    Ok(list)
}
