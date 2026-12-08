//! What a run does, by what the space holds (RFC 0008, "A second run, and a run that stopped"). It
//! looks up the workspace's runs through `byWorkspace`, and the replica's ops through `byOrigin`;
//! the latest run that is not undone decides:
//!
//! | What it finds | What it does |
//! | --- | --- |
//! | No run, or only undone ones | Starts one |
//! | A run in `replaying` or `verifying`, from this replica | Carries it on |
//! | A complete run, and every op of the replica has its record | Nothing: `already_complete` |
//! | A complete run, and the replica holds ops without a record | Hands them to the catch-up |
//! | A run in `verificationFailed` | Refuses with `verification_failed` |
//!
//! A run in `replaying` or `verifying` from another replica is carried on where it ran; this one
//! refuses it.

use nexus_flow_store::migration::decision_files::has_record;
use nexus_flow_store::migration::replay::{ReplayError, StoredRun};
use nexus_flow_store::opened::Opened;

use super::{latest, MigrateError};
use crate::v1_reader::V1Op;

/// What a run does.
#[derive(Debug)]
pub(super) enum Plan {
    Start,
    CarryOn(StoredRun),
    AlreadyComplete(StoredRun),
    /// The complete run, and the op ids of the replica's ops without a record, in v1's order.
    CatchUp(StoredRun, Vec<String>),
    Failed(StoredRun),
}

/// The plan for the replica `replica`, whose ops are `ops`, by the workspace's runs `runs`.
pub(super) async fn plan(
    device: &Opened,
    runs: &[StoredRun],
    replica: &str,
    ops: &[V1Op],
) -> Result<Plan, MigrateError> {
    let Some(run) = latest(runs) else {
        return Ok(Plan::Start);
    };
    match run.state.as_str() {
        "replaying" | "verifying" if run.replica == replica => Ok(Plan::CarryOn(run.clone())),
        "replaying" | "verifying" => Err(MigrateError::OtherReplica {
            run: run.id.clone(),
            replica: run.replica.clone(),
        }),
        "verificationFailed" => Ok(Plan::Failed(run.clone())),
        _ => {
            let late = without_record(device, ops).await?;
            if late.is_empty() {
                Ok(Plan::AlreadyComplete(run.clone()))
            } else {
                Ok(Plan::CatchUp(run.clone(), late))
            }
        }
    }
}

/// The op ids of `ops` that no record in the space names, in their order.
async fn without_record(device: &Opened, ops: &[V1Op]) -> Result<Vec<String>, ReplayError> {
    let mut late = Vec::new();
    for op in ops {
        if !has_record(device, &op.op_id).await? {
            late.push(op.op_id.clone());
        }
    }
    Ok(late)
}
