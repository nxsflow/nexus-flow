//! Verifying a run (RFC 0008, "Verifying"). After the last change, the run checks what arrived
//! against v1's fold, object by object, and is complete only when nothing differs:
//!
//! - every v1 item is a ticket with the same fields, parent, links, labels and deletion
//!   ([`tickets`]);
//! - every note is a note with the same body, author and time, and no redacted note shows
//!   ([`notes`]);
//! - every memory that is not forgotten is its decision, no forgotten memory is one, and every
//!   decision file of the base branch is its decision ([`decisions`]);
//! - every closed item is `done` with its work links, or `canceled` ([`closed`]);
//! - every op has exactly one record in the run, and a record's payload is the op and checks
//!   against its signature where v1 recorded the op as `own` or `verified` ([`records`]).
//!
//! Each difference is a [`Mismatch`] with the v1 value and the space's value. Verifying reads
//! the space and the log only, so a second run checks a run again the same way.

mod closed;
mod decisions;
mod notes;
mod records;
mod tickets;

use std::fmt;

use serde::{Deserialize, Serialize};

use nexus_flow_store::migration::closed as stored_closed;
use nexus_flow_store::migration::replay::{self, ReplayError};
use nexus_flow_store::opened::Opened;

use crate::decision_files::DecisionFilesError;
use crate::replay::fold::{Fold, FoldError};
use crate::replay::memories::{MemoryError, MemoryReplay};
use crate::v1_reader::V1Op;

/// A mismatch about a ticket's fields, parent, links, labels or deletion.
pub const KIND_TICKET: &str = "ticket";
/// A mismatch about a note.
pub const KIND_NOTE: &str = "note";
/// A mismatch about a memory's decision.
pub const KIND_MEMORY: &str = "memory";
/// A mismatch about a decision file's decision.
pub const KIND_DECISION_FILE: &str = "decision_file";
/// A mismatch about a closed item's resolution or work.
pub const KIND_CLOSED: &str = "closed";
/// A mismatch about an op's migration record.
pub const KIND_RECORD: &str = "record";

/// A ticket's title, as the ticket fields are named: by their v2 name.
pub const FIELD_TITLE: &str = "title";

/// One difference between v1 and the space: about which `kind` of object, the `item` it is (a v1
/// item id, a v1 note id, a memory key, a file's path or an op id), which `field`, and the value
/// v1 holds and the value the space holds (`v2`, as RFC 0008's `late_conflict` names it), `None`
/// where a side holds none.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Mismatch {
    pub kind: String,
    pub item: String,
    pub field: String,
    pub v1: Option<String>,
    pub v2: Option<String>,
}

impl Mismatch {
    pub(crate) fn new(
        kind: &str,
        item: &str,
        field: &str,
        v1: Option<String>,
        v2: Option<String>,
    ) -> Mismatch {
        Mismatch {
            kind: kind.to_owned(),
            item: item.to_owned(),
            field: field.to_owned(),
            v1,
            v2,
        }
    }
}

/// Why a run could not be verified.
#[derive(Debug)]
pub enum VerifyError {
    /// v1's reducers could not fold an op.
    Fold(FoldError),
    Memory(MemoryError),
    /// The decision files or the base branch could not be read.
    DecisionFiles(DecisionFilesError),
    /// The space could not be read.
    Read(ReplayError),
}

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VerifyError::Fold(e) => e.fmt(f),
            VerifyError::Memory(e) => e.fmt(f),
            VerifyError::DecisionFiles(e) => e.fmt(f),
            VerifyError::Read(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for VerifyError {}

impl From<FoldError> for VerifyError {
    fn from(e: FoldError) -> Self {
        VerifyError::Fold(e)
    }
}

impl From<MemoryError> for VerifyError {
    fn from(e: MemoryError) -> Self {
        VerifyError::Memory(e)
    }
}

impl From<DecisionFilesError> for VerifyError {
    fn from(e: DecisionFilesError) -> Self {
        VerifyError::DecisionFiles(e)
    }
}

impl From<ReplayError> for VerifyError {
    fn from(e: ReplayError) -> Self {
        VerifyError::Read(e)
    }
}

impl From<nexus_flow_store::migration::memories::MemoryDecisionError> for VerifyError {
    fn from(e: nexus_flow_store::migration::memories::MemoryDecisionError) -> Self {
        VerifyError::Memory(MemoryError::Decision(e))
    }
}

/// Verifies the run `run`, which replayed `ops`, against the space of `opened`, and returns every
/// mismatch, ordered by kind, item, field and values, bytewise.
pub async fn verify(
    opened: &Opened,
    run: &str,
    ops: &[V1Op],
) -> Result<Vec<Mismatch>, VerifyError> {
    let moved = replay::resume(opened, run).await?.tickets;
    let mut fold = Fold::new();
    let mut memory = MemoryReplay::new(run);
    for (position, op) in ops.iter().enumerate() {
        if op.domain == "task" {
            fold.step(op)?;
        }
        memory.rebuild(op, position as i64).await?;
    }
    let mut found = tickets::check(opened, &fold, &moved).await?;
    found.extend(notes::check(opened, ops, &fold, &moved).await?);
    found.extend(decisions::memories(opened, &memory).await?);
    found.extend(decisions::files(opened).await?);
    let base = stored_closed::base(opened).ok_or(DecisionFilesError::NoGit)?;
    found.extend(closed::check(opened, &fold, &moved, &base).await?);
    found.extend(records::check(opened, run, ops).await?);
    found.sort();
    found.dedup();
    Ok(found)
}

/// The report of a run whose verifying failed, as `migrationRun.report` holds it as JSON: its
/// mismatches, and the run's own reports, such as its dropped fields, when it has any.
#[derive(Debug, Serialize, Deserialize)]
struct Report {
    mismatches: Vec<Mismatch>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    reports: Vec<crate::report::Report>,
}

/// The run's report as JSON: its mismatches, each with its fields in the order of [`Mismatch`]
/// and `null` for a value a side does not hold.
pub fn report(mismatches: &[Mismatch]) -> String {
    failed_report(mismatches, &[])
}

/// [`report`], with the run's own reports `reports` beside the mismatches, so that a refusal
/// prints the run's whole report (NXS-394).
pub fn failed_report(mismatches: &[Mismatch], reports: &[crate::report::Report]) -> String {
    serde_json::to_string(&Report {
        mismatches: mismatches.to_vec(),
        reports: reports.to_vec(),
    })
    .expect("a report of strings serializes")
}

/// The run's own reports a failed run's stored report lists; none when `report` is not one.
pub fn stored_reports(report: &str) -> Vec<crate::report::Report> {
    serde_json::from_str::<Report>(report)
        .map(|r| r.reports)
        .unwrap_or_default()
}

/// The mismatches a run's stored report lists; `None` when `report` is not one.
pub fn stored_mismatches(report: &str) -> Option<Vec<Mismatch>> {
    serde_json::from_str::<Report>(report)
        .ok()
        .map(|r| r.mismatches)
}

#[cfg(test)]
mod tests {
    use super::{report, stored_mismatches, Mismatch};

    #[test]
    fn the_report_is_json_with_each_mismatch_and_reads_back() {
        let m = Mismatch::new("ticket", "6j6v.a", "title", Some("A \"b\"\n".into()), None);
        assert_eq!(
            report(&[m]),
            r#"{"mismatches":[{"kind":"ticket","item":"6j6v.a","field":"title","v1":"A \"b\"\n","v2":null}]}"#
        );
        assert_eq!(report(&[]), r#"{"mismatches":[]}"#);
        let m = Mismatch::new("note", "op", "body", None, Some("x".into()));
        assert_eq!(
            stored_mismatches(&report(std::slice::from_ref(&m))),
            Some(vec![m])
        );
        assert_eq!(stored_mismatches("not json"), None);
    }
}
