//! What the import reports (NXS-427): every ticket it would write or found written, the counts of
//! what it writes, what it lists for the owner to look at, and what it cannot carry. `--check`
//! prints the same report as the import, with `state` `checked`, and writes nothing.

use std::collections::BTreeMap;

use serde::Serialize;

/// The import's report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportReport {
    pub state: ImportState,
    pub snapshot: SnapshotInfo,
    /// The tag the keys are minted with.
    pub tag: String,
    pub counts: ImportCounts,
    /// Every ticket of the snapshot, in Linear's number order.
    pub tickets: Vec<PlannedTicket>,
    /// What the owner may want to look at, ticket by ticket.
    pub reports: Vec<ImportEntry>,
    /// What the import cannot carry, each with how often it occurs.
    pub not_carried: Vec<NotCarried>,
}

/// Whether the report is a dry run's or an import's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportState {
    /// `--check`: nothing was written.
    Checked,
    /// The import wrote what the counts say.
    Imported,
}

/// The snapshot the import read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SnapshotInfo {
    pub workspace: String,
    pub team: String,
    pub exported_at: String,
    pub issues: usize,
}

/// How much the import writes, or wrote. A ticket already in the space counts as `present`, and
/// what it already holds is not counted again.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ImportCounts {
    /// Tickets created.
    pub create: usize,
    /// Tickets an earlier import created.
    pub present: usize,
    /// The created tickets by type.
    pub types: BTreeMap<String, usize>,
    /// The created tickets by status, and resolution for a closed one (`closed/done`).
    pub statuses: BTreeMap<String, usize>,
    /// The created tickets by their Linear state.
    pub linear_states: BTreeMap<String, usize>,
    /// The created tickets by priority, `P0` to `P3`, or `unset`.
    pub priorities: BTreeMap<String, usize>,
    /// The created tickets by label.
    pub labels: BTreeMap<String, usize>,
    pub parent: usize,
    pub depends_on: usize,
    pub mentions: usize,
    pub replaced_by: usize,
    /// Notes added from Linear's comments; each created ticket's first note is not counted.
    pub notes: usize,
    /// Work links added, by kind.
    pub work: BTreeMap<String, usize>,
}

/// One ticket of the snapshot as the import writes it, or as an earlier import wrote it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlannedTicket {
    pub identifier: String,
    pub key: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub status: String,
    pub resolution: Option<String>,
    pub priority: Option<i64>,
    pub labels: Vec<String>,
    /// The parent's identifier.
    pub parent: Option<String>,
    /// Whether an earlier import created it.
    pub present: bool,
}

/// What the report lists for the owner, ticket by ticket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ImportEntry {
    /// A title that starts with `Owner:`, whose type the owner may want to change by hand.
    OwnerTitle {
        ticket: String,
        key: String,
        #[serde(rename = "type")]
        kind: String,
    },
    /// Done in Linear, but no commit on the base branch names it: its work link is the Linear
    /// issue, as an artifact.
    DoneWithoutCommit { ticket: String, key: String },
    /// Its Linear assignee, kept as text.
    AssigneeAsText {
        ticket: String,
        key: String,
        assignee: String,
    },
    /// A parent or relation names an issue the snapshot does not hold: it is not carried.
    OutsideSnapshot {
        ticket: String,
        key: String,
        relation: String,
        target: String,
    },
    /// Its parent has a parent itself, which RFC 0002's two levels do not allow: the parent is
    /// not carried.
    ParentDropped {
        ticket: String,
        key: String,
        parent: String,
    },
    /// A duplicate in Linear without the issue it duplicates: it is closed as canceled.
    DuplicateWithoutTarget { ticket: String, key: String },
    /// An earlier import created it, and Linear has changed these fields since; the space keeps
    /// its own.
    Diverged {
        ticket: String,
        key: String,
        fields: Vec<String>,
    },
    /// Done, and the commits on the base branch name it only by the key its team had before,
    /// such as `NEX-12`: its work links are on main, but the on-main rule reads the ticket's key
    /// and its Linear identifier, so the ticket reads done and not on main.
    NamedOnlyByOldKey {
        ticket: String,
        key: String,
        old: String,
    },
    /// Its text holds a file uploaded to Linear, whose link is signed and expires.
    Upload { ticket: String, key: String },
}

/// Something the import cannot carry, and how often the snapshot holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotCarried {
    pub what: String,
    pub count: usize,
    pub detail: String,
}
