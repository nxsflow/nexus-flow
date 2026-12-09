//! Every note is a note of its item's ticket with the same body, author and time, and no redacted
//! note shows (RFC 0008, "Verifying", "Redacted notes"). A note shows on its ticket unless it is
//! deleted, so a redacted note is checked by its absence; its record's `withheld` outcome is
//! checked with the records. A ticket's first note, the one the move adds with its v1 id, is not
//! a v1 note and is left out. A note on an item v1 does not hold stays out of the space.

use std::collections::{BTreeMap, BTreeSet};

use nexus_flow_store::migration::replay::{self, MovedTickets, ReplayError, ShownNote};
use nexus_flow_store::opened::Opened;

use super::{Mismatch, KIND_NOTE};
use crate::replay::fold::Fold;
use crate::v1_reader::V1Op;

/// The prefix that tells a v1 author from a member id.
const V1_AUTHOR: &str = "v1:";

/// The notes' mismatches.
pub(super) async fn check(
    opened: &Opened,
    ops: &[V1Op],
    fold: &Fold,
    moved: &MovedTickets,
) -> Result<Vec<Mismatch>, ReplayError> {
    let items: BTreeSet<String> = fold.items().into_iter().collect();
    let redacted: BTreeSet<&str> = ops
        .iter()
        .filter(|op| {
            op.domain == "task"
                && op.target_kind == "note"
                && op.op_type == "set"
                && op.field == "deleted"
        })
        .map(|op| op.target_id.as_str())
        .collect();
    let mut shown: BTreeMap<String, Vec<ShownNote>> =
        replay::notes_by_ticket(opened, moved).await?;
    for (item, notes) in shown.iter_mut() {
        let first = format!("Moved from v1 as `{item}`.");
        if let Some(at) = notes.iter().position(|n| n.body == first) {
            notes.remove(at);
        }
    }
    let mut found = Vec::new();
    for op in ops
        .iter()
        .filter(|op| op.domain == "task" && op.target_kind == "note" && op.op_type == "note_add")
    {
        if !items.contains(&op.target_id) {
            continue;
        }
        let note = ShownNote {
            body: op.value.clone().unwrap_or_default(),
            created_at: op.wall_clock.clone().unwrap_or_default(),
            created_by: format!("{V1_AUTHOR}{}", op.author.as_deref().unwrap_or_default()),
        };
        let on_ticket = shown.entry(op.target_id.clone()).or_default();
        let at = on_ticket.iter().position(|n| *n == note);
        match (redacted.contains(op.op_id.as_str()), at) {
            (false, Some(at)) => {
                on_ticket.remove(at);
            }
            (false, None) => found.push(Mismatch::new(
                KIND_NOTE,
                &op.op_id,
                "body",
                Some(note.body),
                None,
            )),
            (true, Some(at)) => {
                on_ticket.remove(at);
                found.push(Mismatch::new(
                    KIND_NOTE,
                    &op.op_id,
                    "deleted",
                    Some("true".to_owned()),
                    Some("false".to_owned()),
                ));
            }
            (true, None) => {}
        }
    }
    for (item, notes) in shown {
        for note in notes {
            found.push(Mismatch::new(
                KIND_NOTE,
                &item,
                "body",
                None,
                Some(note.body),
            ));
        }
    }
    Ok(found)
}
