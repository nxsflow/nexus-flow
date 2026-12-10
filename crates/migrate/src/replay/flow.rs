//! The replay of v1's flow ops (RFC 0008, "How the ops are replayed"): one change per op, in v1's
//! order, each with the op's migration record. Ops on items, edges and labels are replayed here;
//! notes in [`notes`](super::notes); what the model has no field for is kept only in its record
//! ([`dropped`](super::dropped)).
//!
//! For each op, [`FlowReplay::replay`] folds it with v1's reducers ([`Fold`]) and compares the
//! state of the item it touched with the state it last wrote for that item; the difference is the
//! change. The item's first op that leaves a row in v1's views creates its ticket, so keys are
//! minted in the order the items first appear, and the oldest item gets the writer's first key.
//! An op that changed nothing, because it lost to a concurrent write or repeated one, writes its
//! record alone, with `noEffect`.
//!
//! A ticket can link only to a ticket that exists. A link v1 holds to an item that has no ticket
//! yet is left out of the item's ticket, and the item waits; the change that creates the linked
//! item's ticket also writes the links that waited for it. A link to an item v1 never holds stays
//! out, and the op's record keeps it.

use std::collections::{BTreeSet, HashMap};

use nexus_flow_store::migration::replay::{
    self, Field, MovedTickets, Outcome, Relation, ReplayError, Replayed, TicketChange,
};
use nexus_flow_store::opened::Opened;

use super::dropped::{self, DroppedField, Fields};
use super::fold::{Fold, FoldError, ItemState, Value};
use super::notes::Notes;
use super::record::record;
use crate::v1_reader::V1Op;

/// Why an op could not be replayed. Nothing of it is written.
#[derive(Debug)]
pub enum FlowError {
    /// v1's reducers could not fold it (`v1_fold_failed`).
    Fold(FoldError),
    /// The store refused or failed the write.
    Write(ReplayError),
}

impl std::fmt::Display for FlowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FlowError::Fold(e) => e.fmt(f),
            FlowError::Write(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for FlowError {}

impl From<FoldError> for FlowError {
    fn from(e: FoldError) -> Self {
        FlowError::Fold(e)
    }
}

impl From<ReplayError> for FlowError {
    fn from(e: ReplayError) -> Self {
        FlowError::Write(e)
    }
}

/// The replay of one run's flow ops.
pub struct FlowReplay {
    run: String,
    fold: Fold,
    /// What the space holds for each item that has a ticket, as the replay wrote it.
    written: HashMap<String, ItemState>,
    /// The items whose ticket lacks a link to an item that has no ticket yet.
    waiting: BTreeSet<String>,
    notes: Notes,
    fields: Fields,
    tickets: MovedTickets,
}

impl FlowReplay {
    /// The replay of the run whose object id is `run`, which replays `ops`, before its first op.
    /// The replay reads the ops ahead for the notes that end redacted, whose text it withholds.
    pub fn new(run: &str, ops: &[V1Op]) -> FlowReplay {
        FlowReplay {
            run: run.to_owned(),
            fold: Fold::new(),
            written: HashMap::new(),
            waiting: BTreeSet::new(),
            notes: Notes::new(ops),
            fields: Fields::default(),
            tickets: MovedTickets::default(),
        }
    }

    /// The replay of the run `run`, which replays `ops`, carried on after it stopped (RFC 0008,
    /// "A second run, and a run that stopped"): its state is rebuilt from the ops up to the run's
    /// `last` and the tickets the space holds, writing nothing, so the next op's difference is the
    /// same as in a run that never stopped. Returns it with the position of the op to replay next.
    pub async fn carry_on(
        opened: &Opened,
        run: &str,
        ops: &[V1Op],
    ) -> Result<(FlowReplay, i64), FlowError> {
        let resumed = replay::resume(opened, run).await?;
        let mut flow = FlowReplay::new(run, ops);
        flow.tickets = resumed.tickets;
        let next = resumed.last.map_or(0, |last| last + 1);
        for (position, op) in ops.iter().enumerate().take(next as usize) {
            flow.step(None, op, position as i64).await?;
        }
        Ok((flow, next))
    }

    /// The run's object id.
    pub fn run(&self) -> &str {
        &self.run
    }

    /// The tickets the replay wrote.
    pub fn tickets(&self) -> &MovedTickets {
        &self.tickets
    }

    /// Replays `op`, the op at `position` in v1's order, as one change of the repository space of
    /// `opened`, and returns what the move did with it. An op that is not flow's, or of a kind
    /// this replay does not know, is not replayed and returns `None`.
    pub async fn replay(
        &mut self,
        opened: &Opened,
        op: &V1Op,
        position: i64,
    ) -> Result<Option<Outcome>, FlowError> {
        self.step(Some(opened), op, position).await
    }

    /// Folds `op`, the op at `position` in v1's order, and returns what the move would do with
    /// it, writing nothing (`nxs migrate --check`).
    pub async fn fold(&mut self, op: &V1Op, position: i64) -> Result<Option<Outcome>, FlowError> {
        self.step(None, op, position).await
    }

    /// How many items have a ticket in what the replay wrote, or would write.
    pub fn ticket_count(&self) -> usize {
        self.written.len()
    }

    /// Folds `op` and, with `opened`, writes its change; without, it only takes the state the
    /// change leaves, as a run carried on rebuilds what the stopped one wrote.
    async fn step(
        &mut self,
        opened: Option<&Opened>,
        op: &V1Op,
        position: i64,
    ) -> Result<Option<Outcome>, FlowError> {
        if op.domain != "task" {
            return Ok(None);
        }
        match op.target_kind.as_str() {
            "item" | "edge" | "label" => self.item(opened, op, position).await.map(Some),
            "note" => self.note(opened, op, position).await.map(Some),
            _ if dropped::is_dropped(op) => self.drop(opened, op, position).await.map(Some),
            _ => Ok(None),
        }
    }

    /// Replays an op on an item, an edge or a label.
    async fn item(
        &mut self,
        opened: Option<&Opened>,
        op: &V1Op,
        position: i64,
    ) -> Result<Outcome, FlowError> {
        let touched = self.fold.step(op)?;
        let author = op.author.as_deref().unwrap_or_default();
        let at = op.wall_clock.as_deref().unwrap_or_default();
        let mut planned: Vec<(String, ItemState, bool)> = Vec::new();
        let mut changes = Vec::new();
        let item = touched.into_iter().next();
        let mut notes = Vec::new();
        if let Some(item) = &item {
            if let Some(target) = self.fold.state(item) {
                let creating = !self.written.contains_key(item);
                let has = |id: &str| id == item || self.written.contains_key(id);
                let (writable, partial) = restrict(&target, has);
                let before = self.written.get(item).cloned().unwrap_or_default();
                if creating || before != writable {
                    changes.push(diff(item, &before, &writable, creating, author, at));
                }
                planned.push((item.clone(), writable, partial));
                if creating {
                    notes = self.notes.waiting_for(item);
                    for waiting in self.waiting.iter().filter(|w| *w != item) {
                        let Some(target) = self.fold.state(waiting) else {
                            continue;
                        };
                        let (writable, partial) = restrict(&target, has);
                        let before = &self.written[waiting];
                        if *before != writable {
                            changes.push(diff(waiting, before, &writable, false, author, at));
                            planned.push((waiting.clone(), writable, partial));
                        }
                    }
                }
            }
        }
        let outcome = if changes.is_empty() {
            Outcome::NoEffect
        } else {
            Outcome::Applied
        };
        let ticket = item
            .clone()
            .filter(|i| self.written.contains_key(i) || planned.iter().any(|(p, ..)| p == i));
        let replayed = Replayed {
            record: record(&self.run, op, position, item.as_deref(), outcome),
            ticket,
            changes,
            notes,
        };
        write(opened, &mut self.tickets, replayed).await?;
        for (id, state, partial) in planned {
            if partial {
                self.waiting.insert(id.clone());
            } else {
                self.waiting.remove(&id);
            }
            self.written.insert(id, state);
        }
        Ok(outcome)
    }

    /// The run report's `dropped` entries: every ticket that held a custom field or a list field,
    /// with the field and its last value, by ticket, then `what`, then field.
    pub async fn dropped(&self, opened: &Opened) -> Result<Vec<DroppedField>, FlowError> {
        let keys = replay::moved(opened, &self.tickets).await?;
        let name = |item: &str| {
            keys.get(item)
                .map_or_else(|| item.to_owned(), |t| t.key.clone())
        };
        Ok(self.fields.report(&self.fold, name))
    }

    /// Keeps an op the model has no field for only in its record.
    async fn drop(
        &mut self,
        opened: Option<&Opened>,
        op: &V1Op,
        position: i64,
    ) -> Result<Outcome, FlowError> {
        self.fold.step(op)?;
        self.fields.add(op);
        let item = dropped::item(op);
        let ticket = item.clone().filter(|i| self.written.contains_key(i));
        let replayed = Replayed {
            record: record(&self.run, op, position, item.as_deref(), Outcome::Dropped),
            ticket,
            changes: Vec::new(),
            notes: Vec::new(),
        };
        write(opened, &mut self.tickets, replayed).await?;
        Ok(Outcome::Dropped)
    }

    /// Replays an op on a note.
    async fn note(
        &mut self,
        opened: Option<&Opened>,
        op: &V1Op,
        position: i64,
    ) -> Result<Outcome, FlowError> {
        self.fold.step(op)?;
        let written = &self.written;
        let note = self.notes.replay(op, |item| written.contains_key(item));
        let ticket = note.item.clone().filter(|i| written.contains_key(i));
        let replayed = Replayed {
            record: record(&self.run, op, position, note.item.as_deref(), note.outcome),
            ticket,
            changes: Vec::new(),
            notes: note.notes,
        };
        write(opened, &mut self.tickets, replayed).await?;
        Ok(note.outcome)
    }
}

/// Writes `replayed` when `opened` is given.
async fn write(
    opened: Option<&Opened>,
    tickets: &mut MovedTickets,
    replayed: Replayed,
) -> Result<(), ReplayError> {
    match opened {
        Some(opened) => replay::write(opened, tickets, replayed).await,
        None => Ok(()),
    }
}

/// `state` with only the links to items `has` names, and whether any link was left out.
pub(crate) fn restrict(state: &ItemState, has: impl Fn(&str) -> bool) -> (ItemState, bool) {
    let mut out = state.clone();
    let mut partial = false;
    for set in [
        &mut out.depends_on,
        &mut out.contributes_to,
        &mut out.mentions,
    ] {
        let before = set.len();
        set.retain(|to| has(to));
        partial |= set.len() != before;
    }
    if let Some(parent) = &out.parent {
        if !has(parent) {
            out.parent = None;
            partial = true;
        }
    }
    (out, partial)
}

pub(crate) fn field(value: &Value) -> Field {
    match value {
        Value::Text(text) => Field::Text(text.clone()),
        Value::Int(n) => Field::Int(*n),
    }
}

/// The change from `before` to `after` of the ticket of `item`.
pub(crate) fn diff(
    item: &str,
    before: &ItemState,
    after: &ItemState,
    create: bool,
    author: &str,
    at: &str,
) -> TicketChange {
    let mut change = TicketChange::new(item, author, at);
    change.create = create;
    for (name, value) in &after.fields {
        if before.fields.get(name) != Some(value) {
            change.set.push((name, field(value)));
        }
    }
    for name in before.fields.keys() {
        if !after.fields.contains_key(name) {
            change.unset.push(name);
        }
    }
    if before.parent != after.parent {
        change.parent = Some(after.parent.clone());
    }
    for (relation, was, is) in [
        (Relation::DependsOn, &before.depends_on, &after.depends_on),
        (
            Relation::ContributesTo,
            &before.contributes_to,
            &after.contributes_to,
        ),
        (Relation::Mentions, &before.mentions, &after.mentions),
    ] {
        change
            .links_added
            .extend(is.difference(was).map(|id| (relation, id.clone())));
        change
            .links_removed
            .extend(was.difference(is).map(|id| (relation, id.clone())));
    }
    change.labels_added = after.labels.difference(&before.labels).cloned().collect();
    change.labels_removed = before.labels.difference(&after.labels).cloned().collect();
    if before.deleted != after.deleted {
        change.deleted = Some(after.deleted);
    }
    change
}
