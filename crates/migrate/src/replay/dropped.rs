//! What the model has no field for (RFC 0008, "What v1 holds", "Workspaces the move refuses"):
//! custom fields and list fields, which `nxf entry` wrote, the opaque chunks of nexflow.it's
//! plugin, and the links from tickets to chat threads, which lapse with chat. Their ops are
//! folded, so v1's views stay whole, and written as changes that hold only their migration
//! record, with the outcome `dropped` and the op's payload, linked to the item's ticket when it
//! has one.
//!
//! The run's report lists every ticket that held a custom field, with the field and its last
//! value, a string, or a list field, with the field and its last list value, an array of strings;
//! each empty when the field was cleared ([`DroppedField`]). A field of an item that has no
//! ticket is named by the item's v1 id, as a moved memory names an item that did not move.

use std::collections::{BTreeMap, BTreeSet};

use nexus_flow_core::model::MergeStrategy;

use super::fold::Fold;
use crate::v1_reader::V1Op;

/// The report's `what` for a custom field.
const CUSTOM_FIELD: &str = "custom_field";
/// The report's `what` for a list field.
const LIST_FIELD: &str = "list_field";

/// The separator of a composite `target_id` in v1's thread link ops.
const SEP: char = '\u{1f}';

/// A ticket's custom field or list field the move dropped: the run report's `dropped` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DroppedField {
    /// The ticket's key, or the v1 id of an item that has no ticket.
    pub ticket: String,
    /// What was dropped: `custom_field` or `list_field`.
    pub what: &'static str,
    pub field: String,
    /// Its last value in v1's views.
    pub value: DroppedValue,
}

/// The last value of a dropped field, as the report gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DroppedValue {
    /// A custom field's value, a string; empty when it was cleared.
    Text(String),
    /// A list field's values, in their order; empty when it was cleared.
    List(Vec<String>),
}

/// Whether the move keeps `op`, an op of flow, only in its record.
pub(crate) fn is_dropped(op: &V1Op) -> bool {
    matches!(op.target_kind.as_str(), "field" | "chunk" | "thread_link")
}

/// The v1 item a dropped op is about.
pub(crate) fn item(op: &V1Op) -> Option<String> {
    let item = match op.target_kind.as_str() {
        "thread_link" => op.target_id.split(SEP).nth(1)?,
        _ => op.target_id.as_str(),
    };
    (!item.is_empty()).then(|| item.to_owned())
}

/// The custom fields and list fields v1's views hold, by item, kind and field.
#[derive(Default)]
pub(super) struct Fields {
    held: BTreeSet<(String, &'static str, String)>,
}

impl Fields {
    /// Takes note of `op` when it sets a custom field, or adds to or removes from a list field.
    pub fn add(&mut self, op: &V1Op) {
        if op.target_kind != "field" || op.target_id.is_empty() || op.field.is_empty() {
            return;
        }
        let what = match op.op_type.as_str() {
            "add" | "remove" => LIST_FIELD,
            other if MergeStrategy::from_item_set_op_type(other).is_some() => CUSTOM_FIELD,
            _ => return,
        };
        self.held
            .insert((op.target_id.clone(), what, op.field.clone()));
    }

    /// The report's entries, each named by `name`, by ticket, then `what`, then field, bytewise.
    pub fn report(&self, fold: &Fold, name: impl Fn(&str) -> String) -> Vec<DroppedField> {
        let mut custom: BTreeMap<&str, BTreeMap<String, String>> = BTreeMap::new();
        let mut lists: BTreeMap<&str, BTreeMap<String, Vec<String>>> = BTreeMap::new();
        let mut report: Vec<DroppedField> = self
            .held
            .iter()
            .map(|(item, what, field)| {
                let value = if *what == LIST_FIELD {
                    let lists = lists.entry(item).or_insert_with(|| fold.list_fields(item));
                    DroppedValue::List(lists.get(field).cloned().unwrap_or_default())
                } else {
                    let custom = custom
                        .entry(item)
                        .or_insert_with(|| fold.custom_fields(item));
                    DroppedValue::Text(custom.get(field).cloned().unwrap_or_default())
                };
                DroppedField {
                    ticket: name(item),
                    what,
                    field: field.clone(),
                    value,
                }
            })
            .collect();
        report.sort_by(|a, b| (&a.ticket, a.what, &a.field).cmp(&(&b.ticket, b.what, &b.field)));
        report
    }
}
