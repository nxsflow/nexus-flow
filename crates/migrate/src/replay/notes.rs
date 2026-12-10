//! The replay of v1's notes (RFC 0008, "What each change writes"). A `note_add` becomes a
//! `ticketsNote` of its item's ticket, with the op's author and time, in the op's own change.
//!
//! A note can name an item whose ticket does not exist yet, when its op comes before the item's
//! first op in v1's order. Such a note waits, as a link to an item without a ticket does: its op
//! writes its record alone, with `noEffect`, and the change that creates the item's ticket also
//! writes the notes that waited for it, each with its own author and time. A note on an item v1
//! never holds stays out of the space, and its op's record keeps it.
//!
//! A redacted note's text is never written ("Redacted notes"). v1's redactions are a grow-only set
//! of tombstones, and a note's redaction comes after it in v1's order, so the replay learns from
//! the run's ops, before the first one, which notes end redacted. Such a note is created deleted
//! with an empty body, and the records of its `note_add` and of its redactions are `withheld`:
//! they keep the op's metadata and signature, but no payload.

use std::collections::{HashMap, HashSet};

use nexus_flow_store::migration::replay::{NoteChange, Outcome};

use crate::v1_reader::V1Op;

/// What one note op writes.
pub(crate) struct NoteOp {
    /// The v1 item the op is about, when the replay knows it.
    pub item: Option<String>,
    /// The notes it writes.
    pub notes: Vec<NoteChange>,
    pub outcome: Outcome,
}

/// The notes of one run's replay.
pub(crate) struct Notes {
    /// The v1 note ids that end redacted.
    redacted: HashSet<String>,
    /// The item of every note added so far, by v1 note id.
    items: HashMap<String, String>,
    /// The notes of items that have no ticket yet, by v1 item id.
    waiting: HashMap<String, Vec<NoteChange>>,
}

impl Notes {
    /// The notes of a run that replays `ops`.
    pub fn new(ops: &[V1Op]) -> Notes {
        Notes {
            redacted: ops
                .iter()
                .filter(|op| is_redaction(op))
                .map(|op| op.target_id.clone())
                .collect(),
            items: HashMap::new(),
            waiting: HashMap::new(),
        }
    }

    /// What the note op `op` writes; `has_ticket` names the items that have a ticket.
    pub fn replay(&mut self, op: &V1Op, has_ticket: impl Fn(&str) -> bool) -> NoteOp {
        if op.op_type != "note_add" {
            return NoteOp {
                item: self.items.get(&op.target_id).cloned(),
                notes: Vec::new(),
                outcome: if is_redaction(op) {
                    Outcome::Withheld
                } else {
                    Outcome::NoEffect
                },
            };
        }
        let item = op.target_id.clone();
        self.items.insert(op.op_id.clone(), item.clone());
        let withheld = self.redacted.contains(&op.op_id);
        let note = NoteChange {
            body: (!withheld).then(|| op.value.clone().unwrap_or_default()),
            ..NoteChange::new(
                &op.op_id,
                &item,
                op.author.as_deref().unwrap_or_default(),
                op.wall_clock.as_deref().unwrap_or_default(),
            )
        };
        let (notes, outcome) = if has_ticket(&item) {
            (vec![note], Outcome::Applied)
        } else {
            self.waiting.entry(item.clone()).or_default().push(note);
            (Vec::new(), Outcome::NoEffect)
        };
        NoteOp {
            item: Some(item),
            notes,
            outcome: if withheld { Outcome::Withheld } else { outcome },
        }
    }

    /// The notes that waited for the ticket of `item`, which the change creating it writes.
    pub fn waiting_for(&mut self, item: &str) -> Vec<NoteChange> {
        self.waiting.remove(item).unwrap_or_default()
    }
}

/// Whether `op` redacts a note: v1 folds a note's `set` of `deleted` into a tombstone, whatever
/// its value.
pub(crate) fn is_redaction(op: &V1Op) -> bool {
    op.domain == "task" && op.target_kind == "note" && op.op_type == "set" && op.field == "deleted"
}
