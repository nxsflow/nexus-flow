//! The import of a Linear team's tickets (NXS-427): what the repository space holds of an earlier
//! import ([`Held`]), and the changes an import writes ([`NewTicket`], [`LinkChange`],
//! [`NewWork`], [`NewNote`]). Which ticket gets which change is the migrate crate's mapping; this
//! module only reads and writes.
//!
//! An imported ticket keeps its Linear identifier, such as `NXS-427`, in `v1Id`, the id the
//! ticket had before v2 (decided by pm, NXS-427), so `byV1Id` finds it and the on-main rule reads
//! commit titles that name it. Every write is one change, and a change names tickets by their
//! identifier.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use nocentraldb::{Object, ObjectId, Space, Value};

use super::replay::Field;
use crate::id::SpaceId;
use crate::members;
use crate::members::MemberError;
use crate::opened::Opened;
use crate::tickets::keys::{BY_KEY, TICKETS};
use crate::write::WriteError;

/// What the repository space holds of the tickets an import names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Held {
    /// The tickets that hold a Linear identifier in `v1Id`, by identifier.
    pub tickets: BTreeMap<String, HeldTicket>,
    /// Each key the import would mint that a ticket already holds, with that ticket's `v1Id`.
    pub keys: BTreeMap<String, Option<String>>,
    /// Whether a current member of the space holds the import's tag.
    pub tag_held: bool,
}

/// An imported ticket as the space holds it, its edges named by the identifiers of the imported
/// tickets they point to; an edge to a ticket without a `v1Id` is left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldTicket {
    pub key: String,
    /// The scalar fields an import compares with Linear: `type`, `title`, `status`,
    /// `resolution` and `priority`, those that are set, as text.
    pub fields: BTreeMap<String, String>,
    pub parent: Option<String>,
    pub depends_on: BTreeSet<String>,
    pub mentions: BTreeSet<String>,
    pub replaced_by: Option<String>,
    /// Its notes, each as its `createdAt` and its body.
    pub notes: BTreeSet<(String, String)>,
    /// Its work links, each as its URL, or for a link without one its branch and commit.
    pub work: BTreeSet<String>,
}

/// A ticket an import creates, with its first note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTicket {
    /// The Linear identifier, written into `v1Id`.
    pub identifier: String,
    /// Its key, `<tag>.<Linear number>`.
    pub key: String,
    /// The scalar fields it is created with, by their stored name.
    pub fields: Vec<(&'static str, Field)>,
    pub labels: Vec<String>,
    /// `createdAt`, RFC 3339.
    pub created_at: String,
    /// `updatedAt`, RFC 3339.
    pub updated_at: String,
    /// `createdBy` and `updatedBy`: `linear:` and the creator's name.
    pub by: String,
    /// The body of its first note, which names the Linear identifier and URL.
    pub first_note: String,
}

/// The edges an import adds to one ticket, by identifier. Edges are only ever added.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkChange {
    pub identifier: String,
    pub parent: Option<String>,
    pub depends_on: Vec<String>,
    pub mentions: Vec<String>,
    pub replaced_by: Option<String>,
}

/// What a work link an import adds links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkKind {
    /// A merged pull request.
    Pr,
    /// A branch that holds the commit.
    Branch,
    /// The Linear issue, for a ticket done in Linear that no commit names.
    Artifact,
}

/// A work link an import adds to a ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewWork {
    pub identifier: String,
    pub kind: WorkKind,
    pub url: Option<String>,
    pub branch: Option<String>,
    pub commit: Option<String>,
    /// `createdAt`, RFC 3339.
    pub at: String,
}

impl NewWork {
    /// How [`HeldTicket::work`] names this link.
    pub fn held_as(&self) -> String {
        match &self.url {
            Some(url) => url.clone(),
            None => format!(
                "{}@{}",
                self.branch.as_deref().unwrap_or_default(),
                self.commit.as_deref().unwrap_or_default()
            ),
        }
    }
}

/// A note an import adds to a ticket: a Linear comment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewNote {
    pub identifier: String,
    pub body: String,
    /// `createdAt`, RFC 3339.
    pub created_at: String,
    /// `createdBy`: `linear:` and the author's name.
    pub by: String,
    /// The note it answers, as its `createdAt` and body.
    pub reply_to: Option<(String, String)>,
}

/// Why the import could not read or write the space.
#[derive(Debug)]
pub enum LinearError {
    /// The repository space is not open, or not held.
    NoSpace,
    /// No ticket holds the identifier, and the change does not create it.
    UnknownTicket {
        identifier: String,
    },
    Member(MemberError),
    Write(WriteError),
    Database(nocentraldb::Error),
}

impl std::fmt::Display for LinearError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LinearError::NoSpace => write!(f, "the repository space is not held"),
            LinearError::UnknownTicket { identifier } => {
                write!(f, "no ticket holds the Linear identifier {identifier} yet")
            }
            LinearError::Member(e) => e.fmt(f),
            LinearError::Write(e) => e.fmt(f),
            LinearError::Database(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for LinearError {}

impl From<MemberError> for LinearError {
    fn from(e: MemberError) -> Self {
        LinearError::Member(e)
    }
}

impl From<WriteError> for LinearError {
    fn from(e: WriteError) -> Self {
        LinearError::Write(e)
    }
}

impl From<nocentraldb::Error> for LinearError {
    fn from(e: nocentraldb::Error) -> Self {
        LinearError::Database(e)
    }
}

/// The notes.
const NOTES: &str = "ticketsNote";
/// The work links.
const WORK: &str = "ticketsWork";
/// The tickets by their id before v2.
const BY_V1_ID: &str = "byV1Id";
/// A ticket's notes and work links.
const BY_TICKET: &str = "byTicket";
/// The fields [`HeldTicket::fields`] holds.
const COMPARED: &[&str] = &["type", "title", "status", "resolution"];

/// Reads what the repository space holds of the import of `identifiers`: their tickets, which of
/// the keys `keys` a ticket holds, and whether a current member holds `tag`.
pub async fn held(
    opened: &Opened,
    identifiers: &[String],
    keys: &[String],
    tag: &str,
) -> Result<Held, LinearError> {
    let (space, _) = repository(opened)?;
    let mut found: Vec<(String, Object)> = Vec::new();
    for identifier in identifiers {
        if let Some(object) = by_v1_id(opened, &space, identifier).await? {
            found.push((identifier.clone(), object));
        }
    }
    let names: HashMap<ObjectId, String> = found
        .iter()
        .map(|(identifier, object)| (object.id(), identifier.clone()))
        .collect();
    let name = |value: &Value| -> Result<Option<String>, LinearError> {
        Ok(names.get(&ObjectId::try_from(value)?).cloned())
    };
    let mut tickets = BTreeMap::new();
    for (identifier, object) in &found {
        let mut ticket = HeldTicket {
            key: object.get::<&str>("key")?.unwrap_or_default().to_owned(),
            ..HeldTicket::default()
        };
        for field in COMPARED {
            if let Some(text) = object.get::<&str>(field)? {
                ticket.fields.insert((*field).to_owned(), text.to_owned());
            }
        }
        if let Some(priority) = object.get::<i64>("priority")? {
            ticket
                .fields
                .insert("priority".to_owned(), priority.to_string());
        }
        ticket.parent = match object.get::<ObjectId>("parent")? {
            Some(id) => names.get(&id).cloned(),
            None => None,
        };
        ticket.replaced_by = match object.get::<ObjectId>("replacedBy")? {
            Some(id) => names.get(&id).cloned(),
            None => None,
        };
        for (field, set) in [
            ("dependsOn", &mut ticket.depends_on),
            ("mentions", &mut ticket.mentions),
        ] {
            for value in object.get::<&[Value]>(field)?.unwrap_or_default() {
                if let Some(identifier) = name(value)? {
                    set.insert(identifier);
                }
            }
        }
        let of = vec![Value::from(object.id())];
        for note in opened.find(&space, NOTES, BY_TICKET, of.clone()).await? {
            ticket.notes.insert((
                note.get::<&str>("createdAt")?
                    .unwrap_or_default()
                    .to_owned(),
                note.get::<&str>("body")?.unwrap_or_default().to_owned(),
            ));
        }
        for link in opened.find(&space, WORK, BY_TICKET, of).await? {
            let url = link.get::<&str>("url")?;
            let named = match url {
                Some(url) => url.to_owned(),
                None => format!(
                    "{}@{}",
                    link.get::<&str>("branch")?.unwrap_or_default(),
                    link.get::<&str>("commit")?.unwrap_or_default()
                ),
            };
            ticket.work.insert(named);
        }
        tickets.insert(identifier.clone(), ticket);
    }
    let mut held_keys = BTreeMap::new();
    for key in keys {
        let holders = opened
            .find(&space, TICKETS, BY_KEY, vec![Value::from(key.as_str())])
            .await?;
        if let Some(holder) = holders.first() {
            let v1 = holder.get::<&str>("v1Id")?.map(str::to_owned);
            held_keys.insert(key.clone(), v1);
        }
    }
    let tag_held = members::list(opened)
        .await?
        .iter()
        .any(|m| m.tag.as_deref() == Some(tag));
    Ok(Held {
        tickets,
        keys: held_keys,
        tag_held,
    })
}

/// Creates the ticket `ticket` with its first note, as one change.
pub async fn create(opened: &Opened, ticket: &NewTicket) -> Result<(), LinearError> {
    let (space, _) = repository(opened)?;
    opened
        .write(&space, |w| {
            let mut values = vec![
                ("key", Value::from(ticket.key.as_str())),
                ("v1Id", Value::from(ticket.identifier.as_str())),
                ("createdAt", Value::from(ticket.created_at.as_str())),
                ("updatedAt", Value::from(ticket.updated_at.as_str())),
                ("createdBy", Value::from(ticket.by.as_str())),
                ("updatedBy", Value::from(ticket.by.as_str())),
            ];
            for (name, value) in &ticket.fields {
                values.push((name, field(value)));
            }
            if !ticket.labels.is_empty() {
                values.push((
                    "labels",
                    Value::add(ticket.labels.iter().map(String::as_str)),
                ));
            }
            let id = w.create(TICKETS, values)?;
            w.create(
                NOTES,
                [
                    ("ticket", Value::from(id)),
                    ("body", Value::from(ticket.first_note.as_str())),
                    ("createdAt", Value::from(ticket.created_at.as_str())),
                    ("createdBy", Value::from(ticket.by.as_str())),
                ],
            )?;
            Ok(())
        })
        .await?;
    Ok(())
}

/// Adds the edges of `link` to its ticket, as one change.
pub async fn link(opened: &Opened, link: &LinkChange) -> Result<(), LinearError> {
    let (space, _) = repository(opened)?;
    let id = ticket(opened, &space, &link.identifier).await?;
    let mut values: Vec<(&'static str, Value)> = Vec::new();
    if let Some(parent) = &link.parent {
        values.push(("parent", Value::from(ticket(opened, &space, parent).await?)));
    }
    if let Some(target) = &link.replaced_by {
        values.push((
            "replacedBy",
            Value::from(ticket(opened, &space, target).await?),
        ));
    }
    for (field, list) in [
        ("dependsOn", &link.depends_on),
        ("mentions", &link.mentions),
    ] {
        let mut of = Vec::with_capacity(list.len());
        for identifier in list {
            of.push(ticket(opened, &space, identifier).await?);
        }
        if !of.is_empty() {
            values.push((field, Value::add(of)));
        }
    }
    if values.is_empty() {
        return Ok(());
    }
    opened
        .write(&space, |w| {
            w.update(TICKETS, id, values)?;
            Ok(())
        })
        .await?;
    Ok(())
}

/// Adds the work link `work` to its ticket, as one change, created by the member that writes.
pub async fn work(opened: &Opened, work: &NewWork) -> Result<(), LinearError> {
    let (space, handle) = repository(opened)?;
    let id = ticket(opened, &space, &work.identifier).await?;
    let me = me(handle).await?;
    let kind = match work.kind {
        WorkKind::Pr => "pr",
        WorkKind::Branch => "branch",
        WorkKind::Artifact => "artifact",
    };
    let mut values = vec![
        ("ticket", Value::from(id)),
        ("kind", Value::from(kind)),
        ("createdAt", Value::from(work.at.as_str())),
        ("createdBy", Value::from(me.as_str())),
    ];
    for (name, value) in [
        ("url", &work.url),
        ("branch", &work.branch),
        ("commit", &work.commit),
    ] {
        if let Some(value) = value {
            values.push((name, Value::from(value.as_str())));
        }
    }
    if work.kind == WorkKind::Pr {
        values.push(("state", Value::from("merged")));
        values.push(("stateAt", Value::from(work.at.as_str())));
    }
    opened
        .write(&space, |w| {
            w.create(WORK, values)?;
            Ok(())
        })
        .await?;
    Ok(())
}

/// Adds the note `note` to its ticket, as one change; the note it answers is the ticket's note
/// with the same time and body.
pub async fn note(opened: &Opened, note: &NewNote) -> Result<(), LinearError> {
    let (space, _) = repository(opened)?;
    let id = ticket(opened, &space, &note.identifier).await?;
    let mut reply_to = None;
    if let Some((at, body)) = &note.reply_to {
        for other in opened
            .find(&space, NOTES, BY_TICKET, vec![Value::from(id)])
            .await?
        {
            if other.get::<&str>("createdAt")? == Some(at.as_str())
                && other.get::<&str>("body")? == Some(body.as_str())
            {
                reply_to = Some(other.id());
                break;
            }
        }
    }
    let mut values = vec![
        ("ticket", Value::from(id)),
        ("body", Value::from(note.body.as_str())),
        ("createdAt", Value::from(note.created_at.as_str())),
        ("createdBy", Value::from(note.by.as_str())),
    ];
    if let Some(reply_to) = reply_to {
        values.push(("replyTo", Value::from(reply_to)));
    }
    opened
        .write(&space, |w| {
            w.create(NOTES, values)?;
            Ok(())
        })
        .await?;
    Ok(())
}

/// The repository space and its handle: the first open space, which must be held.
fn repository(opened: &Opened) -> Result<(SpaceId, &Space), LinearError> {
    match opened.spaces().first() {
        Some((id, Some(space))) => Ok((*id, space)),
        _ => Err(LinearError::NoSpace),
    }
}

async fn by_v1_id(
    opened: &Opened,
    space: &SpaceId,
    identifier: &str,
) -> Result<Option<Object>, LinearError> {
    let mut found = opened
        .find(space, TICKETS, BY_V1_ID, vec![Value::from(identifier)])
        .await?;
    Ok((!found.is_empty()).then(|| found.remove(0)))
}

/// The ticket that holds the identifier `identifier`.
async fn ticket(
    opened: &Opened,
    space: &SpaceId,
    identifier: &str,
) -> Result<ObjectId, LinearError> {
    by_v1_id(opened, space, identifier)
        .await?
        .map(|o| o.id())
        .ok_or_else(|| LinearError::UnknownTicket {
            identifier: identifier.to_owned(),
        })
}

/// The member the database writes as in `space`.
async fn me(space: &Space) -> Result<String, LinearError> {
    space
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.is_self)
        .map(|m| m.id.to_string())
        .ok_or(LinearError::NoSpace)
}

fn field(value: &Field) -> Value {
    match value {
        Field::Text(text) => Value::from(text.as_str()),
        Field::Int(n) => Value::from(*n),
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod run;

#[cfg(not(target_arch = "wasm32"))]
pub use run::{begin, ImportRun, ImportRunError};

#[cfg(test)]
mod tests;
