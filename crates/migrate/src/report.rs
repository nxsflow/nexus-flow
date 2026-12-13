//! The report `nxs migrate` prints (RFC 0008, "What the move reports"): the run's state, the
//! workspace it read, the counts, what can hold work stored nowhere else (`reports`), and what
//! verifying found (`mismatches`). Every array is present, empty when there is nothing to say, and
//! `reports` is ordered by `kind`, then by the report's own keys, bytewise.

pub(crate) mod build;
pub mod probes;

use serde::{Deserialize, Serialize};

use crate::verify::Mismatch;

/// The state a report gives (RFC 0008, "What the move reports").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportState {
    Complete,
    AlreadyComplete,
    CaughtUp,
    /// `--check`.
    Checked,
    /// `--undo`.
    Undone,
    /// The report beside a refusal with `verification_failed`, which lists the mismatches.
    VerificationFailed,
}

/// The v1 workspace a run read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceInfo {
    /// The `.nxs/` folder, as the command was given it.
    pub path: String,
    /// Its stream id when it is bound to one, else its `replica_uuid`.
    pub id: String,
    /// The replica's `replica_uuid`.
    pub replica: String,
    /// The prefix of the item ids the replica mints.
    pub prefix: String,
    pub plugin: String,
    pub schema: i64,
}

/// What the move did, or would do, counted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    /// The flow and memory ops the run replays.
    pub ops: i64,
    pub applied: i64,
    pub no_effect: i64,
    pub dropped: i64,
    pub withheld: i64,
    /// The late ops a catch-up wrote into the run.
    pub late: i64,
    pub late_conflicts: i64,
    /// The chat ops of the log, which do not move.
    pub chat_ops_skipped: i64,
    pub tickets: i64,
    pub notes: i64,
    pub memories: i64,
    pub decision_files: i64,
}

/// One thing the team decides about (RFC 0008, "What the move reports").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Report {
    ParkedWork {
        branch: String,
        commit: String,
    },
    SecondWorkingCopy {
        path: String,
        clean: bool,
    },
    OtherReplicas {
        site: i64,
        prefix: String,
        last_op_at: String,
    },
    Dropped {
        ticket: String,
        what: String,
        field: String,
        /// A custom field's value as a string, a list field's as an array of strings.
        value: serde_json::Value,
    },
    LateConflict {
        ticket: String,
        field: String,
        v1: Option<String>,
        v2: Option<String>,
    },
    /// A note a late redaction withheld after it moved with its text: no read shows the text, but
    /// it stays in the change history of every member and at the relay (NXS-378).
    RedactedInHistory {
        ticket: String,
        /// The v1 id of the note.
        note: String,
        /// Whether a catch-up has yet to withhold the note: `--check` lists the late redactions a
        /// catch-up would write as pending (NXS-419). JSON leaves it out when it is `false`.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        pending: bool,
    },
    ForgottenMemory {
        key: String,
        introduction: String,
        body: String,
        forgotten_at: String,
    },
    UnresolvedSupersedes {
        decision: String,
        names: String,
    },
    V1WorkspaceElsewhere {
        path: String,
    },
    V1Binary {
        path: String,
        /// What its `--version` printed; `None` when it failed or did not answer in time.
        version: Option<String>,
    },
    V1Service {
        registered: bool,
    },
    /// Only in the report of an undo: a deleted ticket that a member other than the migration
    /// member changed, whose work in v2 stays only in the deleted ticket (NXS-394).
    ChangedAfterMove {
        /// Its v2 key.
        ticket: String,
        /// The id of the v1 item it was moved from.
        v1: String,
        /// The members that changed it, in member-id order.
        members: Vec<String>,
    },
}

/// The report of a run, a check or an undo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationReport {
    pub state: ReportState,
    /// The v1 workspace the run read; `None` for a run that moves decision files only.
    pub workspace: Option<WorkspaceInfo>,
    pub space: String,
    /// The run's object id.
    pub run: Option<String>,
    /// The id of the run's migration member.
    pub member: Option<String>,
    /// The migration member's ticket tag.
    pub tag: Option<String>,
    pub counts: Counts,
    pub verified: bool,
    pub reports: Vec<Report>,
    pub mismatches: Vec<Mismatch>,
}

impl MigrationReport {
    /// The report as JSON, with `reports` in its order.
    pub fn to_json(&self) -> String {
        let mut report = self.clone();
        report.order();
        serde_json::to_string(&report).expect("a report always serializes")
    }

    /// A report [`MigrationReport::to_json`] printed, as a run's `report` stores it.
    pub fn from_json(text: &str) -> Option<MigrationReport> {
        serde_json::from_str(text).ok()
    }

    /// Orders `reports` by `kind`, then by the report's own keys in their order, bytewise.
    pub fn order(&mut self) {
        self.reports.sort_by_cached_key(Report::order_key);
    }
}

impl Report {
    /// The report's `kind`.
    pub fn kind(&self) -> String {
        let value = serde_json::to_value(self).expect("a report always serializes");
        value["kind"].as_str().unwrap_or_default().to_owned()
    }

    /// The report's own keys with their values, in the order RFC 0008 prints them.
    pub fn fields(&self) -> Vec<(&'static str, serde_json::Value)> {
        let value = serde_json::to_value(self).expect("a report always serializes");
        self.keys()
            .iter()
            .map(|k| (*k, value[*k].clone()))
            .collect()
    }

    /// The report's `kind`, then the values of its own keys in their order, each as the bytes
    /// JSON prints it with.
    fn order_key(&self) -> Vec<Vec<u8>> {
        let mut key = vec![self.kind().into_bytes()];
        key.extend(self.fields().iter().map(|(_, v)| text(v)));
        key
    }

    /// The report's own keys, in the order RFC 0008 prints them.
    fn keys(&self) -> &'static [&'static str] {
        match self {
            Report::ParkedWork { .. } => &["branch", "commit"],
            Report::SecondWorkingCopy { .. } => &["path", "clean"],
            Report::OtherReplicas { .. } => &["site", "prefix", "last_op_at"],
            Report::Dropped { .. } => &["ticket", "what", "field", "value"],
            Report::LateConflict { .. } => &["ticket", "field", "v1", "v2"],
            Report::RedactedInHistory { pending: true, .. } => &["ticket", "note", "pending"],
            Report::RedactedInHistory { .. } => &["ticket", "note"],
            Report::ForgottenMemory { .. } => &["key", "introduction", "body", "forgotten_at"],
            Report::UnresolvedSupersedes { .. } => &["decision", "names"],
            Report::V1WorkspaceElsewhere { .. } => &["path"],
            Report::V1Binary { .. } => &["path", "version"],
            Report::V1Service { .. } => &["registered"],
            Report::ChangedAfterMove { .. } => &["ticket", "v1", "members"],
        }
    }
}

/// A value's bytes: a string's own, anything else as JSON prints it.
fn text(value: &serde_json::Value) -> Vec<u8> {
    match value {
        serde_json::Value::String(s) => s.as_bytes().to_vec(),
        other => other.to_string().into_bytes(),
    }
}
