//! v1's fold, one op at a time (RFC 0008, "The fold decides, not the op"). A v1 op's effect
//! depends on what its writer had seen: a write that lost a last-writer-wins register to a
//! concurrent one changes nothing, and an edge removal removes only the adds it observed. So the
//! move folds every op with v1's own flow reducer into an in-memory v1 store, in v1's order, and
//! reads after each op the state of the items it touched. The difference between two states is
//! what the op changed; after the last op, every item's state is what v1's views hold.
//!
//! The state is named in v2's terms, by RFC 0002's table ("Migration"): `completion_criterion` is
//! `completionCriterion`, `P1` is the priority `1`, `archived` is `archivedAt`, the `parent` edge
//! (or v1's retired `belongs_to`) is `parent`, and `deleted` is the object's deletion. Links still
//! name v1 item ids; the writer resolves them to tickets.

use std::collections::{BTreeMap, BTreeSet};

use nexus_flow_core::model::{EdgeKind, ItemRow};
use nexus_flow_core::store::Store;

use super::record::v1_op;
use crate::v1_reader::V1Op;

/// v1's flow domain.
const FLOW: &str = "task";

/// The separator of a composite `target_id` in v1's edge and label ops.
const SEP: char = '\u{1f}';

/// The site of the in-memory store. It emits nothing, so its site is never written to an op.
const FOLD_SITE: i64 = 0;

/// A field value of a ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Text(String),
    Int(i64),
}

/// What v1's views hold for one item, in v2's terms.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemState {
    /// The ticket's scalar fields that are set, by their v2 name.
    pub fields: BTreeMap<&'static str, Value>,
    /// The v1 id of its parent.
    pub parent: Option<String>,
    pub depends_on: BTreeSet<String>,
    pub contributes_to: BTreeSet<String>,
    pub mentions: BTreeSet<String>,
    pub labels: BTreeSet<String>,
    pub deleted: bool,
}

impl ItemState {
    /// The value of the field `name`, by its v2 name; `None` when it is unset.
    pub fn field(&self, name: &str) -> Option<Value> {
        self.fields.get(name).cloned()
    }
}

/// Why an op could not be folded.
#[derive(Debug)]
pub struct FoldError {
    /// The op whose fold failed.
    pub op_id: String,
    pub message: String,
}

impl std::fmt::Display for FoldError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "v1's fold failed on the op {}: {}",
            self.op_id, self.message
        )
    }
}

impl std::error::Error for FoldError {}

/// v1's views, folded op by op in memory.
pub struct Fold {
    store: Store,
}

impl Default for Fold {
    fn default() -> Self {
        Fold::new()
    }
}

impl Fold {
    /// An empty fold, before the first op.
    pub fn new() -> Fold {
        Fold {
            store: Store::open_in_memory(FOLD_SITE),
        }
    }

    /// Folds `op` with v1's reducers, and returns the v1 ids of the items whose state it may have
    /// changed: the item of an item op, the item an edge leaves from, the item a label is on.
    /// An op of another domain or target kind is folded too and names no item.
    pub fn step(&mut self, op: &V1Op) -> Result<Vec<String>, FoldError> {
        self.store.apply(&[v1_op(op)]);
        Ok(touched(op).into_iter().collect())
    }

    /// The state of the item `id`, or `None` while v1's views hold no row for it.
    pub fn state(&self, id: &str) -> Option<ItemState> {
        let row = self.store.get_item(id).ok().flatten()?;
        Some(self.item(row))
    }

    /// Every item v1's views hold, by v1 id, in bytewise order.
    pub fn items(&self) -> Vec<String> {
        let mut ids: Vec<String> = self
            .store
            .list_items()
            .unwrap_or_default()
            .into_iter()
            .map(|row| row.id)
            .collect();
        ids.sort();
        ids
    }

    /// The custom fields v1's views hold set for the item `id`, by field; a cleared field is not
    /// among them.
    pub fn custom_fields(&self, id: &str) -> BTreeMap<String, String> {
        self.store.custom_fields_of(id).unwrap_or_default()
    }

    /// The list fields v1's views hold for the item `id`, by field, each with its entries' values
    /// in v1's order; a cleared list field is not among them.
    pub fn list_fields(&self, id: &str) -> BTreeMap<String, Vec<String>> {
        self.store
            .field_entries_of(id)
            .unwrap_or_default()
            .into_iter()
            .map(|(field, entries)| (field, entries.into_iter().map(|e| e.value).collect()))
            .collect()
    }

    fn item(&self, row: ItemRow) -> ItemState {
        let mut fields = BTreeMap::new();
        let texts = [
            ("type", &row.item_type),
            ("title", &row.title),
            ("description", &row.description),
            ("design", &row.design),
            ("completionCriterion", &row.completion_criterion),
            ("status", &row.status),
            ("due", &row.due),
            ("deferUntil", &row.defer_until),
            ("assignee", &row.assignee),
            ("closingComment", &row.closing_comment),
            ("closedAt", &row.closed_at),
            ("archivedAt", &row.archived),
        ];
        for (name, value) in texts {
            if let Some(value) = value {
                fields.insert(name, Value::Text(value.clone()));
            }
        }
        if let Some(priority) = row.priority.as_deref().and_then(priority) {
            fields.insert("priority", Value::Int(priority));
        }
        let set = |kind| -> BTreeSet<String> {
            self.store.targets_of(&row.id, kind).into_iter().collect()
        };
        let parent = self
            .store
            .parents_of(&row.id)
            .into_iter()
            .next()
            .or_else(|| row.belongs_to.clone());
        ItemState {
            fields,
            parent,
            depends_on: set(EdgeKind::Dep),
            contributes_to: set(EdgeKind::ContributesTo),
            mentions: set(EdgeKind::Mentions),
            labels: self
                .store
                .labels_of(&row.id)
                .unwrap_or_default()
                .into_iter()
                .collect(),
            deleted: row.deleted.as_deref() == Some("1"),
        }
    }
}

/// v1's priority, its label (`P0` to `P4`) or its ordinal, as RFC 0002's `0` to `4`.
fn priority(value: &str) -> Option<i64> {
    let n: i64 = value.strip_prefix('P').unwrap_or(value).parse().ok()?;
    (0..=4).contains(&n).then_some(n)
}

/// The item an op may change, by v1 id.
pub(crate) fn touched(op: &V1Op) -> Option<String> {
    if op.domain != FLOW {
        return None;
    }
    match op.target_kind.as_str() {
        "item" => Some(op.target_id.clone()),
        "edge" | "label" => op
            .target_id
            .split(SEP)
            .next()
            .filter(|id| !id.is_empty())
            .map(str::to_owned),
        _ => None,
    }
}
