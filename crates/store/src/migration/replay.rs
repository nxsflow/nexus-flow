//! The move's write of one replayed v1 op (RFC 0008, "How the ops are replayed", "The migration
//! records"). [`write`] writes, as one change through the move's write path, the op's difference
//! to the tickets it touched and the op's migration record, so a reader never sees half an op and
//! a run that stops can carry on from the next op:
//!
//! - A ticket's first change creates it, with a key minted for the member that writes, its v1 id
//!   in `v1Id`, `createdAt` and `updatedAt` the op's time, `createdBy` and `updatedBy` `v1:` and
//!   the op's author, and the note "Moved from v1 as `<id>`." with the same author and time.
//! - A later change sets and unsets the fields, links and labels the op changed, with `updatedAt`
//!   and `updatedBy` from the op; a deletion or restore comes after them, so a deleted ticket
//!   keeps its fields.
//! - A note is a `ticketsNote` of its item's ticket, with its op's author and time; a redacted
//!   note is created deleted, with an empty body ([`notes`]).
//! - An op with no effect writes its record alone.
//!
//! Tickets are named by their v1 id. The run keeps the tickets it wrote in [`MovedTickets`],
//! deleted ones included, which an index does not find; a ticket it does not hold there is looked
//! up through `byV1Id`. The caller names only items that have a ticket, or the one this change
//! creates. [`start_run`] writes the run the records link to.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

use nocentraldb::{ObjectId, Value};

use crate::id::SpaceId;
use crate::opened::Opened;
use crate::tickets::keys::{self, KeyError, TICKETS};
use crate::write::{Write, WriteError};

mod notes;
mod resume;
mod runs;
mod withhold;

pub use notes::{moved_notes, MovedNote, NoteChange};
pub use resume::{notes_by_ticket, resume, Resumed, ShownNote};
pub(crate) use runs::members as run_members;
pub use runs::{end_run, runs, set_member, set_report, set_state, StoredRun};
pub use withhold::{note_by_id, note_ids};

/// The collection of a run.
pub(super) const RUNS: &str = "migrationRun";
/// The collection of the records.
pub(super) const RECORDS: &str = "migrationRecord";
/// The collection of the notes.
pub(super) const NOTES: &str = "ticketsNote";
/// The records by run, in position order.
pub(super) const BY_RUN: &str = "byRun";
/// A ticket's notes, oldest first.
pub(super) const BY_TICKET: &str = "byTicket";
/// The tickets by v1 id.
const BY_V1_ID: &str = "byV1Id";
/// The prefix that tells a v1 author from a member id (RFC 0002, "Who created a ticket").
const V1_AUTHOR: &str = "v1:";

/// A run as it starts (RFC 0008, "The migration run").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunStart {
    /// The v1 workspace's identity: its stream id, else its `replica_uuid`.
    pub workspace: String,
    /// The `replica_uuid` and `prefix` of the replica the run reads.
    pub replica: String,
    /// The migration member's id.
    pub member: String,
    /// RFC 3339.
    pub started_at: String,
    /// How many ops the run will replay.
    pub ops: i64,
}

/// What the move did with an op.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Applied,
    NoEffect,
    Dropped,
    Withheld,
    LateConflict,
}

impl Outcome {
    fn parse(text: &str) -> Option<Outcome> {
        [
            Outcome::Applied,
            Outcome::NoEffect,
            Outcome::Dropped,
            Outcome::Withheld,
            Outcome::LateConflict,
        ]
        .into_iter()
        .find(|o| o.as_str() == text)
    }

    fn as_str(self) -> &'static str {
        match self {
            Outcome::Applied => "applied",
            Outcome::NoEffect => "noEffect",
            Outcome::Dropped => "dropped",
            Outcome::Withheld => "withheld",
            Outcome::LateConflict => "lateConflict",
        }
    }
}

/// An op's migration record, without the ticket it links, which [`Replayed::ticket`] names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The object id of the run.
    pub run: String,
    /// The v1 `op_id`.
    pub origin: String,
    pub position: i64,
    /// Domain, target kind, op type and field, joined by `/`.
    pub kind: String,
    /// The v1 item id or memory key.
    pub item: String,
    pub author: Option<String>,
    pub wall_clock: Option<String>,
    pub lamport: i64,
    pub site: i64,
    pub key_id: Option<String>,
    pub sig: Option<String>,
    pub provenance: String,
    /// The op's canonical bytes, base64url.
    pub payload: Option<String>,
    pub outcome: Outcome,
}

/// A scalar field's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Field {
    Text(String),
    Int(i64),
}

/// A relation field that holds several tickets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    DependsOn,
    ContributesTo,
    Mentions,
}

impl Relation {
    fn field(self) -> &'static str {
        match self {
            Relation::DependsOn => "dependsOn",
            Relation::ContributesTo => "contributesTo",
            Relation::Mentions => "mentions",
        }
    }
}

/// What one op changed on one ticket, named by v1 ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketChange {
    /// The ticket's v1 item id.
    pub v1_id: String,
    /// Whether this change creates the ticket.
    pub create: bool,
    /// Scalar fields set, by their v2 name.
    pub set: Vec<(&'static str, Field)>,
    /// Scalar fields unset.
    pub unset: Vec<&'static str>,
    /// The parent, by v1 id: `Some(None)` unsets it, `None` leaves it.
    pub parent: Option<Option<String>>,
    pub links_added: Vec<(Relation, String)>,
    pub links_removed: Vec<(Relation, String)>,
    pub labels_added: Vec<String>,
    pub labels_removed: Vec<String>,
    /// `Some(true)` deletes the ticket after its fields, `Some(false)` restores it first.
    pub deleted: Option<bool>,
    /// The op's v1 author, as v1 wrote it.
    pub author: String,
    /// The op's time, RFC 3339.
    pub at: String,
}

impl TicketChange {
    /// A change of the ticket `v1_id` that changes nothing yet, by `author` at `at`.
    pub fn new(v1_id: &str, author: &str, at: &str) -> TicketChange {
        TicketChange {
            v1_id: v1_id.to_owned(),
            create: false,
            set: Vec::new(),
            unset: Vec::new(),
            parent: None,
            links_added: Vec::new(),
            links_removed: Vec::new(),
            labels_added: Vec::new(),
            labels_removed: Vec::new(),
            deleted: None,
            author: author.to_owned(),
            at: at.to_owned(),
        }
    }

    /// The v1 ids of the other tickets it names.
    fn named(&self) -> impl Iterator<Item = &str> {
        let parent = self.parent.iter().flatten().map(String::as_str);
        let links = self
            .links_added
            .iter()
            .chain(&self.links_removed)
            .map(|(_, id)| id.as_str());
        parent.chain(links)
    }
}

/// One replayed op: its record, the ticket the record links, and what it changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replayed {
    pub record: Record,
    /// The v1 id of the ticket the op wrote to, for a flow op on an item that has one.
    pub ticket: Option<String>,
    /// The tickets it changed; at most one is created.
    pub changes: Vec<TicketChange>,
    /// The notes it adds, after the tickets' changes.
    pub notes: Vec<NoteChange>,
}

/// Why a replayed op could not be written. Nothing of it is written.
#[derive(Debug)]
pub enum ReplayError {
    /// The repository space is not open, or not held.
    NoSpace,
    /// A v1 id names no ticket, and the change does not create it.
    UnknownItem {
        v1_id: String,
    },
    /// One change creates more than one ticket.
    TwoCreates,
    Key(KeyError),
    Write(WriteError),
    Database(nocentraldb::Error),
}

impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReplayError::NoSpace => write!(f, "the repository space is not held"),
            ReplayError::UnknownItem { v1_id } => {
                write!(f, "the v1 item {v1_id} has no ticket yet")
            }
            ReplayError::TwoCreates => write!(f, "one replayed op creates one ticket at most"),
            ReplayError::Key(e) => e.fmt(f),
            ReplayError::Write(e) => e.fmt(f),
            ReplayError::Database(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ReplayError {}

impl From<KeyError> for ReplayError {
    fn from(e: KeyError) -> Self {
        ReplayError::Key(e)
    }
}

impl From<WriteError> for ReplayError {
    fn from(e: WriteError) -> Self {
        ReplayError::Write(e)
    }
}

impl From<nocentraldb::Error> for ReplayError {
    fn from(e: nocentraldb::Error) -> Self {
        ReplayError::Database(e)
    }
}

/// The tickets a run has written, by v1 id, and the notes, by v1 note id.
#[derive(Debug, Default)]
pub struct MovedTickets {
    pub(super) ids: HashMap<String, ObjectId>,
    notes: HashMap<String, ObjectId>,
}

impl MovedTickets {
    /// Whether the v1 item `v1_id` has a ticket the run wrote.
    pub fn contains(&self, v1_id: &str) -> bool {
        self.ids.contains_key(v1_id)
    }

    /// The ticket the run wrote for the v1 item `v1_id`.
    pub(crate) fn get(&self, v1_id: &str) -> Option<ObjectId> {
        self.ids.get(v1_id).copied()
    }
}

/// Writes a run as it starts, in state `replaying`, and returns its object id.
pub async fn start_run(opened: &Opened, start: RunStart) -> Result<String, ReplayError> {
    let space = repository(opened)?;
    let mut run = None;
    opened
        .write_as_move(&space, |w| {
            run = Some(w.create(
                RUNS,
                [
                    ("workspace", Value::from(start.workspace.as_str())),
                    ("replica", Value::from(start.replica.as_str())),
                    ("member", Value::from(start.member.as_str())),
                    ("members", Value::add([start.member.as_str()])),
                    ("startedAt", Value::from(start.started_at.as_str())),
                    ("state", Value::from("replaying")),
                    ("ops", Value::from(start.ops)),
                ],
            )?);
            Ok(())
        })
        .await?;
    Ok(run.expect("the run is created in the change").to_string())
}

/// Writes `replayed` into the repository space of `opened` as one change of the move, which also
/// sets the run's `last` to the op's position, so a run that stops carries on from the op after it.
pub async fn write(
    opened: &Opened,
    moved: &mut MovedTickets,
    replayed: Replayed,
) -> Result<(), ReplayError> {
    write_withholding(opened, moved, replayed, &[]).await
}

/// [`write`], for a redaction that arrives late (NXS-187): the same change also withholds each
/// note of `withhold` that moved with its text, with its `note_add`'s record ([`withhold`]).
pub async fn write_withholding(
    opened: &Opened,
    moved: &mut MovedTickets,
    replayed: Replayed,
    withhold: &[NoteChange],
) -> Result<(), ReplayError> {
    let space = repository(opened)?;
    let withheld = withhold::Withheld::find(opened, &space, withhold).await?;
    let mut creates = replayed.changes.iter().filter(|c| c.create);
    let created = creates.next().map(|c| c.v1_id.clone());
    if creates.next().is_some() {
        return Err(ReplayError::TwoCreates);
    }
    let key = match created {
        Some(_) => Some(keys::mint(opened, &space).await?.to_string()),
        None => None,
    };
    let mut tickets: HashMap<String, ObjectId> = HashMap::new();
    let named = replayed
        .changes
        .iter()
        .flat_map(|c| c.named().chain((!c.create).then_some(c.v1_id.as_str())))
        .chain(replayed.notes.iter().map(|n| n.v1_id.as_str()))
        .chain(replayed.ticket.as_deref());
    for v1_id in named {
        if created.as_deref() == Some(v1_id) || tickets.contains_key(v1_id) {
            continue;
        }
        if let Some(id) = moved.ids.get(v1_id) {
            tickets.insert(v1_id.to_owned(), *id);
            continue;
        }
        let id = find(opened, &space, v1_id)
            .await?
            .ok_or_else(|| ReplayError::UnknownItem {
                v1_id: v1_id.to_owned(),
            })?;
        tickets.insert(v1_id.to_owned(), id);
    }
    let mut notes = Vec::with_capacity(replayed.notes.len());
    let run: ObjectId = replayed
        .record
        .run
        .parse()
        .map_err(|_| ReplayError::UnknownItem {
            v1_id: replayed.record.run.clone(),
        })?;
    opened
        .write_as_move(&space, |w| {
            if let (Some(change), Some(key)) = (replayed.changes.iter().find(|c| c.create), &key) {
                let id = create(w, change, key, &tickets)?;
                tickets.insert(change.v1_id.clone(), id);
            }
            for change in replayed.changes.iter().filter(|c| !c.create) {
                update(w, change, &tickets)?;
            }
            for note in &replayed.notes {
                notes.push((note.note.clone(), notes::create(w, note, &tickets)?));
            }
            withheld.write(w)?;
            let ticket = replayed.ticket.as_ref().map(|v1_id| tickets[v1_id]);
            record(w, &replayed.record, run, ticket)?;
            w.update(RUNS, run, [("last", Value::from(replayed.record.position))])?;
            Ok(())
        })
        .await?;
    moved.ids.extend(tickets);
    moved.notes.extend(notes);
    Ok(())
}

/// The scalar fields of a ticket that a v1 item's fields map to, text and then the priority.
const TEXTS: &[&str] = &[
    "type",
    "title",
    "description",
    "design",
    "completionCriterion",
    "status",
    "due",
    "deferUntil",
    "assignee",
    "closingComment",
    "closedAt",
    "archivedAt",
];

/// A moved ticket as the space holds it, named by v1 ids: what verifying compares with v1's fold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MovedTicket {
    pub key: String,
    /// The scalar fields v1's item fields map to, those that are set.
    pub fields: BTreeMap<String, Field>,
    /// The parent's v1 id.
    pub parent: Option<String>,
    pub depends_on: BTreeSet<String>,
    pub contributes_to: BTreeSet<String>,
    pub mentions: BTreeSet<String>,
    pub labels: BTreeSet<String>,
    pub deleted: bool,
}

/// Every ticket of `moved` as the space holds it, by v1 id. A link to a ticket the run did not
/// write is named by its object id.
pub async fn moved(
    opened: &Opened,
    moved: &MovedTickets,
) -> Result<BTreeMap<String, MovedTicket>, ReplayError> {
    let space = repository(opened)?;
    let v1: HashMap<ObjectId, &str> = moved
        .ids
        .iter()
        .map(|(v1, id)| (*id, v1.as_str()))
        .collect();
    let name = |id: ObjectId| {
        v1.get(&id)
            .map_or_else(|| id.to_string(), |s| (*s).to_owned())
    };
    let mut tickets = BTreeMap::new();
    for (v1_id, id) in &moved.ids {
        let Some(object) = opened.get(&space, TICKETS, *id).await? else {
            continue;
        };
        let mut ticket = MovedTicket {
            key: object.get::<&str>("key")?.unwrap_or_default().to_owned(),
            deleted: object.deleted(),
            parent: object.get::<ObjectId>("parent")?.map(name),
            ..MovedTicket::default()
        };
        for field in TEXTS {
            if let Some(text) = object.get::<&str>(field)? {
                ticket
                    .fields
                    .insert((*field).to_owned(), Field::Text(text.to_owned()));
            }
        }
        if let Some(priority) = object.get::<i64>("priority")? {
            ticket
                .fields
                .insert("priority".to_owned(), Field::Int(priority));
        }
        for (relation, set) in [
            (Relation::DependsOn, &mut ticket.depends_on),
            (Relation::ContributesTo, &mut ticket.contributes_to),
            (Relation::Mentions, &mut ticket.mentions),
        ] {
            for value in object
                .get::<&[Value]>(relation.field())?
                .unwrap_or_default()
            {
                set.insert(name(ObjectId::try_from(value)?));
            }
        }
        for value in object.get::<&[Value]>("labels")?.unwrap_or_default() {
            ticket.labels.insert(<&str>::try_from(value)?.to_owned());
        }
        tickets.insert(v1_id.clone(), ticket);
    }
    Ok(tickets)
}

/// An op's migration record as the space holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredRecord {
    pub origin: String,
    pub position: i64,
    pub kind: String,
    pub item: String,
    pub outcome: Outcome,
    pub provenance: Option<String>,
    pub key_id: Option<String>,
    pub sig: Option<String>,
    /// The op's canonical bytes, base64url; unset for a withheld op and a file.
    pub payload: Option<String>,
}

/// The records of the run `run`, in position order.
pub async fn records(opened: &Opened, run: &str) -> Result<Vec<StoredRecord>, ReplayError> {
    let space = repository(opened)?;
    let run: ObjectId = run.parse().map_err(|_| ReplayError::UnknownItem {
        v1_id: run.to_owned(),
    })?;
    let found = opened
        .find(&space, RECORDS, BY_RUN, vec![Value::from(run)])
        .await?;
    let mut records = Vec::with_capacity(found.len());
    for object in found {
        let text = |name| -> Result<String, nocentraldb::Error> {
            Ok(object.get::<&str>(name)?.unwrap_or_default().to_owned())
        };
        let optional = |name| -> Result<Option<String>, nocentraldb::Error> {
            Ok(object.get::<&str>(name)?.map(str::to_owned))
        };
        records.push(StoredRecord {
            origin: text("origin")?,
            position: object.get::<i64>("position")?.unwrap_or_default(),
            kind: text("kind")?,
            item: text("item")?,
            outcome: Outcome::parse(&text("outcome")?).unwrap_or(Outcome::Applied),
            provenance: optional("provenance")?,
            key_id: optional("keyId")?,
            sig: optional("sig")?,
            payload: optional("payload")?,
        });
    }
    Ok(records)
}

/// The id of the repository space the move writes into, as the marker names it.
pub fn space_id(opened: &Opened) -> Result<String, ReplayError> {
    repository(opened).map(|id| id.to_string())
}

/// The repository space: the first open space, which must be held.
pub(super) fn repository(opened: &Opened) -> Result<SpaceId, ReplayError> {
    match opened.spaces().first() {
        Some((id, Some(_))) => Ok(*id),
        _ => Err(ReplayError::NoSpace),
    }
}

/// The ticket that holds the v1 id `v1_id`.
pub(super) async fn find(
    opened: &Opened,
    space: &SpaceId,
    v1_id: &str,
) -> Result<Option<ObjectId>, ReplayError> {
    let found = opened
        .find(space, TICKETS, BY_V1_ID, vec![Value::from(v1_id)])
        .await?;
    Ok(found.first().map(|t| t.id()))
}

fn author(author: &str) -> String {
    format!("{V1_AUTHOR}{author}")
}

fn field(value: &Field) -> Value {
    match value {
        Field::Text(text) => Value::from(text.as_str()),
        Field::Int(n) => Value::from(*n),
    }
}

/// The ticket ids of the v1 ids `ids`, which the caller resolved.
fn ids<'a>(
    tickets: &HashMap<String, ObjectId>,
    ids: impl Iterator<Item = &'a String>,
) -> Vec<ObjectId> {
    ids.map(|id| tickets[id]).collect()
}

/// The values of the relations and labels a change adds.
fn added(change: &TicketChange, tickets: &HashMap<String, ObjectId>) -> Vec<(&'static str, Value)> {
    let mut values = Vec::new();
    for relation in [
        Relation::DependsOn,
        Relation::ContributesTo,
        Relation::Mentions,
    ] {
        let of = change
            .links_added
            .iter()
            .filter(|(r, _)| *r == relation)
            .map(|(_, id)| id);
        let of = ids(tickets, of);
        if !of.is_empty() {
            values.push((relation.field(), Value::add(of)));
        }
    }
    if !change.labels_added.is_empty() {
        values.push((
            "labels",
            Value::add(change.labels_added.iter().map(String::as_str)),
        ));
    }
    values
}

/// The values of the relations and labels a change removes.
fn removed(
    change: &TicketChange,
    tickets: &HashMap<String, ObjectId>,
) -> Vec<(&'static str, Value)> {
    let mut values = Vec::new();
    for relation in [
        Relation::DependsOn,
        Relation::ContributesTo,
        Relation::Mentions,
    ] {
        let of = change
            .links_removed
            .iter()
            .filter(|(r, _)| *r == relation)
            .map(|(_, id)| id);
        let of = ids(tickets, of);
        if !of.is_empty() {
            values.push((relation.field(), Value::remove(of)));
        }
    }
    if !change.labels_removed.is_empty() {
        values.push((
            "labels",
            Value::remove(change.labels_removed.iter().map(String::as_str)),
        ));
    }
    values
}

/// The scalar fields and the parent a change sets or unsets.
fn scalars(
    change: &TicketChange,
    tickets: &HashMap<String, ObjectId>,
) -> Vec<(&'static str, Value)> {
    let mut values: Vec<(&'static str, Value)> = change
        .set
        .iter()
        .map(|(name, v)| (*name, field(v)))
        .collect();
    values.extend(change.unset.iter().map(|name| (*name, Value::clear())));
    match &change.parent {
        Some(Some(parent)) => values.push(("parent", Value::from(tickets[parent]))),
        Some(None) => values.push(("parent", Value::clear())),
        None => {}
    }
    values
}

/// Creates the ticket of `change`, with the key `key` and its first note.
fn create(
    w: &mut Write<'_, '_>,
    change: &TicketChange,
    key: &str,
    tickets: &HashMap<String, ObjectId>,
) -> Result<ObjectId, WriteError> {
    let by = author(&change.author);
    let mut values = vec![
        ("key", Value::from(key)),
        ("v1Id", Value::from(change.v1_id.as_str())),
        ("createdAt", Value::from(change.at.as_str())),
        ("updatedAt", Value::from(change.at.as_str())),
        ("createdBy", Value::from(by.as_str())),
        ("updatedBy", Value::from(by.as_str())),
    ];
    values.extend(scalars(change, tickets));
    values.extend(added(change, tickets));
    let id = w.create(TICKETS, values)?;
    let note = format!("Moved from v1 as `{}`.", change.v1_id);
    w.create(
        NOTES,
        [
            ("ticket", Value::from(id)),
            ("body", Value::from(note.as_str())),
            ("createdAt", Value::from(change.at.as_str())),
            ("createdBy", Value::from(by.as_str())),
        ],
    )?;
    if change.deleted == Some(true) {
        w.delete(TICKETS, id)?;
    }
    Ok(id)
}

/// Writes what `change` changed on its existing ticket; a deletion comes after its fields.
fn update(
    w: &mut Write<'_, '_>,
    change: &TicketChange,
    tickets: &HashMap<String, ObjectId>,
) -> Result<(), WriteError> {
    let id = tickets[&change.v1_id];
    if change.deleted == Some(false) {
        w.restore(TICKETS, id)?;
    }
    let by = author(&change.author);
    let mut values = vec![
        ("updatedAt", Value::from(change.at.as_str())),
        ("updatedBy", Value::from(by.as_str())),
    ];
    values.extend(scalars(change, tickets));
    values.extend(added(change, tickets));
    w.update(TICKETS, id, values)?;
    let removed = removed(change, tickets);
    if !removed.is_empty() {
        w.update(TICKETS, id, removed)?;
    }
    if change.deleted == Some(true) {
        w.delete(TICKETS, id)?;
    }
    Ok(())
}

/// Creates the op's migration record.
fn record(
    w: &mut Write<'_, '_>,
    record: &Record,
    run: ObjectId,
    ticket: Option<ObjectId>,
) -> Result<(), WriteError> {
    let mut values = vec![
        ("run", Value::from(run)),
        ("source", Value::from("op")),
        ("origin", Value::from(record.origin.as_str())),
        ("position", Value::from(record.position)),
        ("kind", Value::from(record.kind.as_str())),
        ("item", Value::from(record.item.as_str())),
        ("lamport", Value::from(record.lamport)),
        ("site", Value::from(record.site)),
        ("provenance", Value::from(record.provenance.as_str())),
        ("outcome", Value::from(record.outcome.as_str())),
    ];
    if let Some(ticket) = ticket {
        values.push(("ticket", Value::from(ticket)));
    }
    let optional = [
        ("author", &record.author),
        ("wallClock", &record.wall_clock),
        ("keyId", &record.key_id),
        ("sig", &record.sig),
        ("payload", &record.payload),
    ];
    for (name, value) in optional {
        if let Some(value) = value {
            values.push((name, Value::from(value.as_str())));
        }
    }
    w.create(RECORDS, values)?;
    Ok(())
}

#[cfg(test)]
mod tests;
