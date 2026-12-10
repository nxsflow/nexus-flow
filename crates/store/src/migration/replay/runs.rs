//! The runs of a workspace (RFC 0008, "The migration run"): what a second run looks up through
//! `byWorkspace`, and how a run ends. Only the move writes a run, through its write path.

use std::collections::BTreeSet;

use nocentraldb::{Object, ObjectId, Value};

use super::{repository, ReplayError, RUNS};
use crate::opened::Opened;

/// The runs by workspace, in the order they started.
const BY_WORKSPACE: &str = "byWorkspace";

/// A run as the space holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredRun {
    /// Its object id.
    pub id: String,
    pub workspace: String,
    pub replica: String,
    /// The migration member the run writes through now.
    pub member: String,
    /// Every migration member the run wrote through, `member` included, in member-id order: the
    /// one that started it, and each one a run carried on or a catch-up added. A run written
    /// before the field existed has only `member`.
    pub members: BTreeSet<String>,
    pub started_at: String,
    pub state: String,
    pub ops: i64,
    pub last: Option<i64>,
    pub report: Option<String>,
}

/// The runs of the workspace `workspace`, oldest first.
pub async fn runs(opened: &Opened, workspace: &str) -> Result<Vec<StoredRun>, ReplayError> {
    let space = repository(opened)?;
    let mut runs = Vec::new();
    for object in opened
        .find(&space, RUNS, BY_WORKSPACE, vec![Value::from(workspace)])
        .await?
    {
        let text = |name| -> Result<String, nocentraldb::Error> {
            Ok(object.get::<&str>(name)?.unwrap_or_default().to_owned())
        };
        runs.push(StoredRun {
            id: object.id().to_string(),
            workspace: text("workspace")?,
            replica: text("replica")?,
            member: text("member")?,
            members: members(&object)?,
            started_at: text("startedAt")?,
            state: text("state")?,
            ops: object.get::<i64>("ops")?.unwrap_or_default(),
            last: object.get::<i64>("last")?,
            report: object.get::<&str>("report")?.map(str::to_owned),
        });
    }
    Ok(runs)
}

/// Sets the run `run`'s `state`, and its `endedAt` and `report`, as one change of the move.
pub async fn end_run(
    opened: &Opened,
    run: &str,
    state: &str,
    ended_at: &str,
    report: Option<&str>,
) -> Result<(), ReplayError> {
    set(opened, run, state, Some(ended_at), report).await
}

/// Sets the run `run`'s `state` alone, as one change of the move.
pub async fn set_state(opened: &Opened, run: &str, state: &str) -> Result<(), ReplayError> {
    set(opened, run, state, None, None).await
}

/// Sets the run `run`'s `report` alone, as one change of the move: the report `nxs migrate`
/// printed when the run ended, or when a catch-up extended it.
pub async fn set_report(opened: &Opened, run: &str, report: &str) -> Result<(), ReplayError> {
    let space = repository(opened)?;
    let id = id(run)?;
    opened
        .write_as_move(&space, |w| {
            w.update(RUNS, id, [("report", Value::from(report))])?;
            Ok(())
        })
        .await?;
    Ok(())
}

/// Sets the run `run`'s member to `member`, and adds it to the run's members: a run carried on,
/// and a catch-up, write through a new one.
pub async fn set_member(opened: &Opened, run: &str, member: &str) -> Result<(), ReplayError> {
    let space = repository(opened)?;
    let id = id(run)?;
    opened
        .write_as_move(&space, |w| {
            w.update(
                RUNS,
                id,
                [
                    ("member", Value::from(member)),
                    ("members", Value::add([member])),
                ],
            )?;
            Ok(())
        })
        .await?;
    Ok(())
}

async fn set(
    opened: &Opened,
    run: &str,
    state: &str,
    ended_at: Option<&str>,
    report: Option<&str>,
) -> Result<(), ReplayError> {
    let space = repository(opened)?;
    let id = id(run)?;
    let mut values = vec![("state", Value::from(state))];
    if let Some(at) = ended_at {
        values.push(("endedAt", Value::from(at)));
    }
    if let Some(report) = report {
        values.push(("report", Value::from(report)));
    }
    opened
        .write_as_move(&space, |w| {
            w.update(RUNS, id, values.clone())?;
            Ok(())
        })
        .await?;
    Ok(())
}

fn id(run: &str) -> Result<ObjectId, ReplayError> {
    run.parse().map_err(|_| ReplayError::UnknownItem {
        v1_id: run.to_owned(),
    })
}

/// The members of the run `object`: its `members`, and its `member`, which a run written before
/// `members` existed holds alone.
pub(crate) fn members(object: &Object) -> Result<BTreeSet<String>, nocentraldb::Error> {
    let mut members = BTreeSet::new();
    for value in object.get::<&[Value]>("members")?.unwrap_or_default() {
        members.insert(<&str>::try_from(value)?.to_owned());
    }
    if let Some(member) = object.get::<&str>("member")? {
        if !member.is_empty() {
            members.insert(member.to_owned());
        }
    }
    Ok(members)
}
