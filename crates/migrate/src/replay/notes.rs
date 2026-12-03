//! The replay of v1's notes (RFC 0008, "What each change writes"). A `note_add` becomes a
//! `ticketsNote` of its item's ticket, with the op's author and time, in the op's own change.
//!
//! A note can name an item whose ticket does not exist yet, when its op comes before the item's
//! first op in v1's order. Such a note waits, as a link to an item without a ticket does: its op
//! writes its record alone, with `noEffect`, and the change that creates the item's ticket also
//! writes the notes that waited for it, each with its own author and time. A note on an item v1
//! never holds stays out of the space, and its op's record keeps it.

use std::collections::HashMap;

use nexus_flow_store::migration::replay::{NoteChange, Outcome};

use crate::v1_reader::V1Op;

/// What one note op writes.
pub(super) struct NoteOp {
    /// The v1 item the op is about, when the replay knows it.
    pub item: Option<String>,
    /// The notes it writes.
    pub notes: Vec<NoteChange>,
    pub outcome: Outcome,
}

/// The notes of one run's replay.
#[derive(Default)]
pub(super) struct Notes {
    /// The item of every note added so far, by v1 note id.
    items: HashMap<String, String>,
    /// The notes of items that have no ticket yet, by v1 item id.
    waiting: HashMap<String, Vec<NoteChange>>,
}

impl Notes {
    /// What the note op `op` writes; `has_ticket` names the items that have a ticket.
    pub fn replay(&mut self, op: &V1Op, has_ticket: impl Fn(&str) -> bool) -> NoteOp {
        if op.op_type != "note_add" {
            return NoteOp {
                item: self.items.get(&op.target_id).cloned(),
                notes: Vec::new(),
                outcome: Outcome::NoEffect,
            };
        }
        let item = op.target_id.clone();
        self.items.insert(op.op_id.clone(), item.clone());
        let note = NoteChange {
            body: Some(op.value.clone().unwrap_or_default()),
            ..NoteChange::new(
                &op.op_id,
                &item,
                op.author.as_deref().unwrap_or_default(),
                op.wall_clock.as_deref().unwrap_or_default(),
            )
        };
        if has_ticket(&item) {
            return NoteOp {
                item: Some(item),
                notes: vec![note],
                outcome: Outcome::Applied,
            };
        }
        self.waiting.entry(item.clone()).or_default().push(note);
        NoteOp {
            item: Some(item),
            notes: Vec::new(),
            outcome: Outcome::NoEffect,
        }
    }

    /// The notes that waited for the ticket of `item`, which the change creating it writes.
    pub fn waiting_for(&mut self, item: &str) -> Vec<NoteChange> {
        self.waiting.remove(item).unwrap_or_default()
    }
}
