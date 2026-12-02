//! The replay of v1's flow ops on items, edges and labels (RFC 0008, "How the ops are replayed"):
//! one change per op, in v1's order, each with the op's migration record.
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

use nexus_flow_core::model::Op;
use nexus_flow_store::migration::replay::{
    self, Field, MovedTickets, Outcome, Record, Relation, ReplayError, Replayed, TicketChange,
};
use nexus_flow_store::opened::Opened;

use super::fold::{Fold, FoldError, ItemState, Value};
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
    tickets: MovedTickets,
}

impl FlowReplay {
    /// The replay of the run whose object id is `run`, before its first op.
    pub fn new(run: &str) -> FlowReplay {
        FlowReplay {
            run: run.to_owned(),
            fold: Fold::new(),
            written: HashMap::new(),
            waiting: BTreeSet::new(),
            tickets: MovedTickets::default(),
        }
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
    /// `opened`, and returns what the move did with it. An op that is not on an item, an edge or a
    /// label of flow is not replayed here and returns `None`.
    pub async fn replay(
        &mut self,
        opened: &Opened,
        op: &V1Op,
        position: i64,
    ) -> Result<Option<Outcome>, FlowError> {
        if op.domain != "task" || !matches!(op.target_kind.as_str(), "item" | "edge" | "label") {
            return Ok(None);
        }
        let touched = self.fold.step(op)?;
        let author = op.author.as_deref().unwrap_or_default();
        let at = op.wall_clock.as_deref().unwrap_or_default();
        let mut planned: Vec<(String, ItemState, bool)> = Vec::new();
        let mut changes = Vec::new();
        let item = touched.into_iter().next();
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
            record: self.record(op, position, item.as_deref(), outcome),
            ticket,
            changes,
        };
        replay::write(opened, &mut self.tickets, replayed).await?;
        for (id, state, partial) in planned {
            if partial {
                self.waiting.insert(id.clone());
            } else {
                self.waiting.remove(&id);
            }
            self.written.insert(id, state);
        }
        Ok(Some(outcome))
    }

    fn record(&self, op: &V1Op, position: i64, item: Option<&str>, outcome: Outcome) -> Record {
        Record {
            run: self.run.clone(),
            origin: op.op_id.clone(),
            position,
            kind: [&op.domain, &op.target_kind, &op.op_type, &op.field]
                .map(String::as_str)
                .join("/"),
            item: item.unwrap_or(&op.target_id).to_owned(),
            author: op.author.clone(),
            wall_clock: op.wall_clock.clone(),
            lamport: op.lamport,
            site: op.site,
            key_id: op.key_id.clone(),
            sig: op.sig.clone(),
            provenance: op.provenance.clone(),
            payload: Some(base64url(&canonical(op))),
            outcome,
        }
    }
}

/// `state` with only the links to items `has` names, and whether any link was left out.
fn restrict(state: &ItemState, has: impl Fn(&str) -> bool) -> (ItemState, bool) {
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

fn field(value: &Value) -> Field {
    match value {
        Value::Text(text) => Field::Text(text.clone()),
        Value::Int(n) => Field::Int(*n),
    }
}

/// The change from `before` to `after` of the ticket of `item`.
fn diff(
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

/// The op's canonical bytes, from which its signature can be checked again.
fn canonical(op: &V1Op) -> Vec<u8> {
    Op {
        op_id: op.op_id.clone(),
        lamport: op.lamport,
        site: op.site,
        domain: op.domain.clone(),
        target_kind: op.target_kind.clone(),
        target_id: op.target_id.clone(),
        field: op.field.clone(),
        op_type: op.op_type.clone(),
        value: op.value.clone(),
        author: op.author.clone().unwrap_or_default(),
        wall_clock: op.wall_clock.clone().unwrap_or_default(),
        key_id: op.key_id.clone(),
        sig: op.sig.clone(),
    }
    .canonical_bytes()
}

/// `bytes` in base64url without padding, as v1 writes its signatures.
fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=chunk.len() {
            out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::base64url;

    #[test]
    fn base64url_has_no_padding() {
        assert_eq!(base64url(b""), "");
        assert_eq!(base64url(b"f"), "Zg");
        assert_eq!(base64url(b"fo"), "Zm8");
        assert_eq!(base64url(b"foo"), "Zm9v");
        assert_eq!(base64url(&[0xfb, 0xff]), "-_8");
    }
}
