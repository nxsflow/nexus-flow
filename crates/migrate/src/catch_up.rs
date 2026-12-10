//! The catch-up of late ops (RFC 0008, "Several devices"): a replica whose workspace a complete
//! run moved, from another device, holds ops the space has no record of, ops that device wrote and
//! never pushed, or that reached it after the first device read its log. [`catch_up`] writes them
//! into the space's run, one change per late op with its record, in v1's order, as a migration
//! member of the run's own.
//!
//! The fold decides, as in the replay: the catch-up folds every op the space's records hold alone
//! (the base, what the move wrote), ops another replica moved included ([`base`]), and those
//! together with the late ops (the full fold), in v1's order. What differs between the two, a
//! field, the parent, a link, a label or the deletion of an item, is written by the last late op
//! that changed it in the full fold, and only when the space still holds what the move wrote of
//! the base: everything but a link or parent to an item that has no ticket, which the space
//! cannot hold. Where v2 has changed it since, v2's value stays, the op's record is
//! `lateConflict`, and the catch-up reports both values as a [`Mismatch`] of kind
//! [`KIND_LATE_CONFLICT`]. An item that only late ops hold gets its ticket in the change of its
//! first late op, with its state in the full fold. A link or parent to an item that has no ticket
//! yet waits until the change that creates that ticket ([`waiting`]).
//!
//! A late note is written as the replay writes one. A late redaction of a note that moved with its
//! text withholds that note: the change empties its body, deletes it, and withholds its
//! `note_add`'s record, and the catch-up returns the note: reads no longer show its text, but the
//! change that moved it keeps it in the change history (NXS-378). A late memory op, or an op the
//! model has no field for, is kept in its record alone, `dropped`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use nexus_flow_store::migration::replay::{
    self, Field, MovedTicket, NoteChange, Outcome, ReplayError, Replayed, TicketChange,
};
use nexus_flow_store::opened::Opened;

use crate::replay::dropped;
use crate::replay::flow::{self, FlowError};
use crate::replay::fold::{self, Fold, ItemState, Value};
use crate::replay::notes::{self, Notes};
use crate::replay::record::record;
use crate::v1_reader::V1Op;
use crate::verify::Mismatch;

mod base;
mod waiting;

/// The kind of a late conflict, as RFC 0008's report names it.
pub const KIND_LATE_CONFLICT: &str = "late_conflict";

/// What a catch-up found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CaughtUp {
    /// The late conflicts, ordered by item and field.
    pub conflicts: Vec<Mismatch>,
    /// The notes whose text it withheld after they moved with it, ordered by item and note.
    pub redacted: Vec<RedactedNote>,
}

/// A note a late redaction withheld after it moved with its text: no read shows the text, but the
/// change that moved the note keeps it in the change history.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RedactedNote {
    /// The v1 id of the note's item.
    pub item: String,
    /// The v1 id of the note.
    pub note: String,
}

/// One thing about an item that an op can change.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Aspect {
    /// A scalar field, by its v2 name.
    Field(String),
    Parent,
    /// A link of a relation field, by its v2 name, to an item.
    Link(&'static str, String),
    Label(String),
    Deleted,
}

impl Aspect {
    /// The field a conflict about it names.
    fn field(&self) -> &str {
        match self {
            Aspect::Field(name) => name,
            Aspect::Parent => "parent",
            Aspect::Link(relation, _) => relation,
            Aspect::Label(_) => "labels",
            Aspect::Deleted => "deleted",
        }
    }
}

/// What an item holds, aspect by aspect; an aspect it does not hold is absent.
type Aspects = BTreeMap<Aspect, String>;

const DEPENDS_ON: &str = "dependsOn";
const CONTRIBUTES_TO: &str = "contributesTo";
const MENTIONS: &str = "mentions";

fn text(value: &Value) -> String {
    match value {
        Value::Text(text) => text.clone(),
        Value::Int(n) => n.to_string(),
    }
}

fn links(out: &mut Aspects, relations: [(&'static str, &BTreeSet<String>); 3]) {
    for (relation, set) in relations {
        for id in set {
            out.insert(Aspect::Link(relation, id.clone()), id.clone());
        }
    }
}

/// The aspects of an item's state in a fold.
fn of_state(state: Option<&ItemState>) -> Aspects {
    let mut out = Aspects::new();
    let Some(state) = state else {
        return out;
    };
    for (name, value) in &state.fields {
        out.insert(Aspect::Field((*name).to_owned()), text(value));
    }
    if let Some(parent) = &state.parent {
        out.insert(Aspect::Parent, parent.clone());
    }
    links(
        &mut out,
        [
            (DEPENDS_ON, &state.depends_on),
            (CONTRIBUTES_TO, &state.contributes_to),
            (MENTIONS, &state.mentions),
        ],
    );
    for label in &state.labels {
        out.insert(Aspect::Label(label.clone()), label.clone());
    }
    if state.deleted {
        out.insert(Aspect::Deleted, true.to_string());
    }
    out
}

/// The aspects of a ticket as the space holds it.
fn of_ticket(ticket: &MovedTicket) -> Aspects {
    let mut out = Aspects::new();
    for (name, value) in &ticket.fields {
        let value = match value {
            Field::Text(text) => text.clone(),
            Field::Int(n) => n.to_string(),
        };
        out.insert(Aspect::Field(name.clone()), value);
    }
    if let Some(parent) = &ticket.parent {
        out.insert(Aspect::Parent, parent.clone());
    }
    links(
        &mut out,
        [
            (DEPENDS_ON, &ticket.depends_on),
            (CONTRIBUTES_TO, &ticket.contributes_to),
            (MENTIONS, &ticket.mentions),
        ],
    );
    for label in &ticket.labels {
        out.insert(Aspect::Label(label.clone()), label.clone());
    }
    if ticket.deleted {
        out.insert(Aspect::Deleted, true.to_string());
    }
    out
}

/// What the space can hold of `aspects`: a ticket links only to a ticket, so a link or parent to
/// an item `has` does not name is left out, as the move left it out.
fn held(aspects: &Aspects, has: &impl Fn(&str) -> bool) -> Aspects {
    aspects
        .iter()
        .filter(|(aspect, value)| match aspect {
            Aspect::Link(_, id) => has(id),
            Aspect::Parent => has(value),
            _ => true,
        })
        .map(|(aspect, value)| (aspect.clone(), value.clone()))
        .collect()
}

/// The aspects that differ between `a` and `b`.
fn differing(a: &Aspects, b: &Aspects) -> Vec<Aspect> {
    let mut out: Vec<Aspect> = a
        .keys()
        .chain(b.keys())
        .filter(|k| a.get(*k) != b.get(*k))
        .cloned()
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Catches up the late ops of `ops` (the replica's flow and memory ops, in v1's order), those
/// whose op id `late` names, into the run `run`, writing through `writer`. Returns the late
/// conflicts and the notes whose text it withheld.
pub async fn catch_up(
    writer: &Opened,
    run: &str,
    ops: &[V1Op],
    late: &[String],
) -> Result<CaughtUp, FlowError> {
    let records = replay::records(writer, run).await?;
    let ops = &base::with_records(ops, &records);
    let late: HashSet<&str> = late.iter().map(String::as_str).collect();
    let is_late = |op: &V1Op| late.contains(op.op_id.as_str());
    let mut base = Fold::new();
    let mut full = Fold::new();
    // The late op, by index into `ops`, that last changed each aspect of each item.
    let mut owner: HashMap<(String, Aspect), usize> = HashMap::new();
    for (i, op) in ops.iter().enumerate() {
        if !is_late(op) {
            base.step(op)?;
            full.step(op)?;
            continue;
        }
        let item = fold::touched(op);
        let before = item.as_deref().map(|id| of_state(full.state(id).as_ref()));
        full.step(op)?;
        if let (Some(item), Some(before)) = (item, before) {
            let after = of_state(full.state(&item).as_ref());
            for aspect in differing(&before, &after) {
                owner.insert((item.clone(), aspect), i);
            }
        }
    }

    let mut moved = replay::resume(writer, run).await?.tickets;
    let space = replay::moved(writer, &moved).await?;
    let mut position = records
        .iter()
        .map(|r| r.position + 1)
        .max()
        .unwrap_or_default();
    let mut notes = Notes::new(ops);
    let mut waiting = waiting::Waiting::default();
    let mut conflicts = Vec::new();
    let mut redacted = Vec::new();
    for (i, op) in ops.iter().enumerate() {
        if !is_late(op) {
            if op.domain == "task" && op.target_kind == "note" {
                notes.replay(op, |_| true);
            }
            continue;
        }
        let author = op.author.as_deref().unwrap_or_default();
        let at = op.wall_clock.as_deref().unwrap_or_default();
        let mut withhold = Vec::new();
        let replayed = match (op.domain.as_str(), op.target_kind.as_str()) {
            ("task", "item" | "edge" | "label") => {
                let item = fold::touched(op);
                let mut changes = Vec::new();
                let mut outcome = Outcome::NoEffect;
                let mut note_changes = Vec::new();
                if let Some(item) = &item {
                    let has = |id: &str| id == item || moved.contains(id);
                    let state = full.state(item);
                    if !moved.contains(item) {
                        if let Some(state) = state {
                            let (writable, _) = flow::restrict(&state, has);
                            let empty = ItemState::default();
                            changes.push(flow::diff(item, &empty, &writable, true, author, at));
                            waiting.wait_all(item, &state, &has);
                            changes.extend(waited(
                                &mut waiting,
                                item,
                                &full,
                                &base,
                                &has,
                                author,
                                at,
                            ));
                            note_changes = notes.waiting_for(item);
                            outcome = Outcome::Applied;
                        }
                    } else if let Some(ticket) = space.get(item) {
                        let was = of_state(base.state(item).as_ref());
                        let is = of_state(state.as_ref());
                        let holds = of_ticket(ticket);
                        let could_hold = held(&was, &has);
                        let mut change = TicketChange::new(item, author, at);
                        let mut changed = false;
                        for aspect in differing(&was, &is) {
                            if owner.get(&(item.clone(), aspect.clone())) != Some(&i) {
                                continue;
                            }
                            if holds.get(&aspect) != could_hold.get(&aspect) {
                                conflicts.push(Mismatch::new(
                                    KIND_LATE_CONFLICT,
                                    item,
                                    aspect.field(),
                                    is.get(&aspect).cloned(),
                                    holds.get(&aspect).cloned(),
                                ));
                                outcome = Outcome::LateConflict;
                                continue;
                            }
                            if waiting.wait(item, &aspect, state.as_ref(), &has) {
                                continue;
                            }
                            changed |= apply(
                                &mut change,
                                &aspect,
                                state.as_ref(),
                                base.state(item).as_ref(),
                                &has,
                            );
                        }
                        if changed {
                            changes.push(change);
                            if outcome != Outcome::LateConflict {
                                outcome = Outcome::Applied;
                            }
                        }
                    }
                }
                let ticket = item.clone().filter(|i| {
                    moved.contains(i) || changes.iter().any(|c| c.create && &c.v1_id == i)
                });
                Replayed {
                    record: record(run, op, position, item.as_deref(), outcome),
                    ticket,
                    changes,
                    notes: note_changes,
                }
            }
            ("task", "note") => {
                let note = notes.replay(op, |item| moved.contains(item));
                if notes::is_redaction(op) {
                    withhold = moved_with_text(ops, &op.target_id, &is_late);
                    redacted.extend(withhold.iter().map(RedactedNote::of));
                }
                let ticket = note.item.clone().filter(|i| moved.contains(i));
                Replayed {
                    record: record(run, op, position, note.item.as_deref(), note.outcome),
                    ticket,
                    changes: Vec::new(),
                    notes: note.notes,
                }
            }
            _ => {
                let item = dropped::is_dropped(op).then(|| dropped::item(op)).flatten();
                let ticket = item.clone().filter(|i| moved.contains(i));
                Replayed {
                    record: record(run, op, position, item.as_deref(), Outcome::Dropped),
                    ticket,
                    changes: Vec::new(),
                    notes: Vec::new(),
                }
            }
        };
        replay::write_withholding(writer, &mut moved, replayed, &withhold).await?;
        position += 1;
    }
    conflicts.sort();
    redacted.sort();
    redacted.dedup();
    Ok(CaughtUp {
        conflicts,
        redacted,
    })
}

/// The notes a catch-up of the late ops of `ops` into the run `run` would withhold, read through
/// `opened` without writing: those a late redaction hits after they moved with their text, as
/// [`catch_up`] returns them, ordered by item and note (NXS-419).
pub async fn pending_redactions(
    opened: &Opened,
    run: &str,
    ops: &[V1Op],
    late: &[String],
) -> Result<Vec<RedactedNote>, ReplayError> {
    let records = replay::records(opened, run).await?;
    let ops = &base::with_records(ops, &records);
    let late: HashSet<&str> = late.iter().map(String::as_str).collect();
    let is_late = |op: &V1Op| late.contains(op.op_id.as_str());
    let mut redacted: Vec<RedactedNote> = ops
        .iter()
        .filter(|op| is_late(op) && op.domain == "task" && op.target_kind == "note")
        .filter(|op| notes::is_redaction(op))
        .flat_map(|op| moved_with_text(ops, &op.target_id, &is_late))
        .map(|n| RedactedNote::of(&n))
        .collect();
    redacted.sort();
    redacted.dedup();
    Ok(redacted)
}

impl RedactedNote {
    /// The note `withheld`, a change that withholds a note.
    fn of(withheld: &NoteChange) -> RedactedNote {
        RedactedNote {
            item: withheld.v1_id.clone(),
            note: withheld.note.clone(),
        }
    }
}

/// The changes that write what waited for the ticket of `created`, which the change of the same
/// late op creates: one per waiting item, each aspect as `full` holds it.
fn waited(
    waiting: &mut waiting::Waiting,
    created: &str,
    full: &Fold,
    base: &Fold,
    has: &impl Fn(&str) -> bool,
    author: &str,
    at: &str,
) -> Vec<TicketChange> {
    let mut changes: BTreeMap<String, TicketChange> = BTreeMap::new();
    for (item, aspect) in waiting.take(created) {
        let change = changes
            .entry(item.clone())
            .or_insert_with(|| TicketChange::new(&item, author, at));
        apply(
            change,
            &aspect,
            full.state(&item).as_ref(),
            base.state(&item).as_ref(),
            has,
        );
    }
    changes.into_values().collect()
}

/// Adds `aspect`, as `full` holds it, to `change`; `base` is what the move wrote. Returns whether
/// it did: a link to an item without a ticket stays out, as in the replay.
fn apply(
    change: &mut TicketChange,
    aspect: &Aspect,
    full: Option<&ItemState>,
    base: Option<&ItemState>,
    has: &impl Fn(&str) -> bool,
) -> bool {
    let empty = ItemState::default();
    let full = full.unwrap_or(&empty);
    let base = base.unwrap_or(&empty);
    match aspect {
        Aspect::Field(name) => {
            let key = full
                .fields
                .keys()
                .chain(base.fields.keys())
                .find(|k| **k == name.as_str());
            let Some(key) = key else {
                return false;
            };
            match full.fields.get(key) {
                Some(value) => change.set.push((key, flow::field(value))),
                None => change.unset.push(key),
            }
        }
        Aspect::Parent => {
            if full.parent.as_deref().is_some_and(|p| !has(p)) {
                return false;
            }
            change.parent = Some(full.parent.clone());
        }
        Aspect::Link(relation, id) => {
            if !has(id) {
                return false;
            }
            let set = match *relation {
                DEPENDS_ON => &full.depends_on,
                CONTRIBUTES_TO => &full.contributes_to,
                _ => &full.mentions,
            };
            let relation = match *relation {
                DEPENDS_ON => replay::Relation::DependsOn,
                CONTRIBUTES_TO => replay::Relation::ContributesTo,
                _ => replay::Relation::Mentions,
            };
            if set.contains(id) {
                change.links_added.push((relation, id.clone()));
            } else {
                change.links_removed.push((relation, id.clone()));
            }
        }
        Aspect::Label(label) => {
            if full.labels.contains(label) {
                change.labels_added.push(label.clone());
            } else {
                change.labels_removed.push(label.clone());
            }
        }
        Aspect::Deleted => change.deleted = Some(full.deleted),
    }
    true
}

/// The note `note` as it moved with its text, when its `note_add` is among `ops` and has a
/// record: what a late redaction of it withholds.
fn moved_with_text(ops: &[V1Op], note: &str, is_late: &impl Fn(&V1Op) -> bool) -> Vec<NoteChange> {
    ops.iter()
        .filter(|op| op.op_id == note && op.op_type == "note_add" && !is_late(op))
        .map(|op| NoteChange {
            body: Some(op.value.clone().unwrap_or_default()),
            ..NoteChange::new(
                &op.op_id,
                &op.target_id,
                op.author.as_deref().unwrap_or_default(),
                op.wall_clock.as_deref().unwrap_or_default(),
            )
        })
        .collect()
}
