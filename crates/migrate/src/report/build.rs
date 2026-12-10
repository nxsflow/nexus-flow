//! The report's parts, from what a run or a check found and from what the space holds.
//!
//! The counts of a run come from the space: its `ops`, and its records by outcome, a record of a
//! decision file (`kind` `decision-file:<blob>`) counted as a file, a record after the run's ops
//! counted as a late op of a catch-up; the notes are the `note_add` ops applied; the tickets are
//! those its records link; the memories are the decisions its migration members wrote that are
//! not decision files. A check counts the same from its fold of the ops, writing nothing.

use std::collections::{BTreeMap, BTreeSet};

use nexus_flow_store::decisions::{self, DecisionFilter};

use crate::command::CommandError;
use nexus_flow_store::migration::replay::{self, MovedTicket, Outcome, ReplayError, StoredRun};
use nexus_flow_store::migration::undo as space;
use nexus_flow_store::opened::Opened;

use super::{Counts, Report};
use crate::catch_up::RedactedNote;
use crate::decision_files::UnresolvedSupersedes;
use crate::replay::dropped::{DroppedField, DroppedValue};
use crate::replay::memories::ForgottenMemory;
use crate::v1_reader::V1Op;
use crate::verify::Mismatch;

/// The `kind` a decision file's record starts with.
const DECISION_FILE: &str = "decision-file:";
/// The `kind` of a record of an op that adds a note.
const NOTE_ADD: &str = "task/note/note_add/";
/// v1's flow and memory domains, the ops that move; every other op is chat's.
const MOVED_DOMAINS: [&str; 2] = ["task", "fact"];

pub(crate) fn dropped(field: DroppedField) -> Report {
    Report::Dropped {
        ticket: field.ticket,
        what: field.what.to_owned(),
        field: field.field,
        value: match field.value {
            DroppedValue::Text(text) => serde_json::Value::from(text),
            DroppedValue::List(list) => serde_json::Value::from(list),
        },
    }
}

pub(crate) fn forgotten(memory: ForgottenMemory) -> Report {
    Report::ForgottenMemory {
        key: memory.key,
        introduction: memory.introduction.unwrap_or_default(),
        body: memory.body,
        forgotten_at: memory.forgotten_at,
    }
}

pub(crate) fn unresolved(name: UnresolvedSupersedes) -> Report {
    Report::UnresolvedSupersedes {
        decision: name.decision,
        names: name.names,
    }
}

/// The late conflicts of the run `run`, each naming its ticket by key.
pub(crate) async fn late_conflicts(
    opened: &Opened,
    run: &str,
    conflicts: &[Mismatch],
) -> Result<Vec<Report>, ReplayError> {
    if conflicts.is_empty() {
        return Ok(Vec::new());
    }
    let keys = keys(opened, run).await?;
    Ok(conflicts
        .iter()
        .map(|c| Report::LateConflict {
            ticket: key(&keys, &c.item),
            field: c.field.clone(),
            v1: c.v1.clone(),
            v2: c.v2.clone(),
        })
        .collect())
}

/// The notes a late redaction withheld in the run `run`, or with `pending` would withhold, each
/// naming its ticket by key.
pub(crate) async fn redacted(
    opened: &Opened,
    run: &str,
    notes: &[RedactedNote],
    pending: bool,
) -> Result<Vec<Report>, ReplayError> {
    if notes.is_empty() {
        return Ok(Vec::new());
    }
    let keys = keys(opened, run).await?;
    Ok(notes
        .iter()
        .map(|n| Report::RedactedInHistory {
            ticket: key(&keys, &n.item),
            note: n.note.clone(),
            pending,
        })
        .collect())
}

/// The tickets the run `run` wrote, by v1 item id.
async fn keys(opened: &Opened, run: &str) -> Result<BTreeMap<String, MovedTicket>, ReplayError> {
    let resumed = replay::resume(opened, run).await?;
    replay::moved(opened, &resumed.tickets).await
}

/// The key of the ticket of the v1 item `item`, or the v1 id when it has none.
fn key(keys: &BTreeMap<String, MovedTicket>, item: &str) -> String {
    keys.get(item)
        .map_or_else(|| item.to_owned(), |t| t.key.clone())
}

/// How many of `ops`, every op of the log, are chat's.
pub(crate) fn chat_ops(ops: &[V1Op]) -> i64 {
    ops.iter()
        .filter(|op| !MOVED_DOMAINS.contains(&op.domain.as_str()))
        .count() as i64
}

/// Counts one op's outcome; a `note_add` applied is a note.
pub(crate) fn tally(counts: &mut Counts, outcome: Outcome, note_add: bool) {
    match outcome {
        Outcome::Applied => counts.applied += 1,
        Outcome::NoEffect => counts.no_effect += 1,
        Outcome::Dropped => counts.dropped += 1,
        Outcome::Withheld => counts.withheld += 1,
        Outcome::LateConflict => counts.late_conflicts += 1,
    }
    if note_add && outcome == Outcome::Applied {
        counts.notes += 1;
    }
}

/// Whether `op` adds a note.
pub(crate) fn is_note_add(op: &V1Op) -> bool {
    op.domain == "task" && op.target_kind == "note" && op.op_type == "note_add"
}

/// The counts of the run `run` as the space holds it; `ops` is every op of the log.
pub(crate) async fn counts(
    opened: &Opened,
    run: &StoredRun,
    ops: &[V1Op],
) -> Result<Counts, CommandError> {
    let mut counts = Counts {
        ops: run.ops,
        chat_ops_skipped: chat_ops(ops),
        ..Counts::default()
    };
    for record in replay::records(opened, &run.id).await? {
        if record.kind.starts_with(DECISION_FILE) {
            counts.decision_files += 1;
        } else if record.position >= run.ops {
            counts.late += 1;
            if record.outcome == Outcome::LateConflict {
                counts.late_conflicts += 1;
            }
        } else {
            tally(
                &mut counts,
                record.outcome,
                record.kind.starts_with(NOTE_ADD),
            );
        }
    }
    let tickets = space::run_tickets(opened, &run.id).await?;
    counts.tickets = tickets.len() as i64;
    let members = space::members_of(opened, &run.member).await?;
    let written = decisions::list_full(opened, &DecisionFilter::default())
        .await?
        .into_iter()
        .filter(|d| members.contains(&d.author))
        .count() as i64;
    counts.memories = written - counts.decision_files;
    Ok(counts)
}

/// The run's tag: the tag of the keys of the tickets it wrote; `None` when it wrote none.
pub(crate) async fn tag(opened: &Opened, run: &str) -> Result<Option<String>, ReplayError> {
    let tags: BTreeSet<String> = space::run_tickets(opened, run)
        .await?
        .into_iter()
        .filter_map(|t| t.key.split_once('.').map(|(tag, _)| tag.to_owned()))
        .collect();
    Ok(tags.into_iter().next())
}
