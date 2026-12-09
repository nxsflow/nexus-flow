//! The report `nxs migrate` prints (RFC 0008, "What the move reports"): the run's state, the
//! workspace it read, the counts, what can hold work stored nowhere else (`reports`), and what
//! verifying found (`mismatches`). Every array is present, empty when there is nothing to say, and
//! `reports` is ordered by `kind`, then by the report's own keys, bytewise.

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
        version: String,
    },
    V1Service {
        registered: bool,
    },
}

/// The report of a run, a check or an undo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationReport {
    pub state: ReportState,
    pub workspace: WorkspaceInfo,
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
        String::new()
    }

    /// A report [`MigrationReport::to_json`] printed, as a run's `report` stores it.
    pub fn from_json(text: &str) -> Option<MigrationReport> {
        let _ = text;
        None
    }
}
