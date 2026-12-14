//! Rolling a move back on the replica it runs in (RFC 0008, "Rolling back"; NXS-188).
//!
//! [`undo`] reads the replica's marker, which names the run, and, while the space's run is not
//! undone yet:
//!
//! 1. deletes every ticket a record of the run links, a late one a catch-up wrote included, with
//!    its notes, work links and references, one ticket per change;
//! 2. writes one decision that supersedes every decision in force a migration member of the run
//!    wrote, titled "The move from v1 of <workspace> was undone";
//! 3. sets the run `undone`, with its `endedAt`.
//!
//! It then restores the header of `db.sqlite` from the marker and removes the marker, after which
//! v1 writes to the replica again. The space is rolled back before the replica, so an undo that
//! stops half way leaves the marker, and a second `--undo` finishes it: a deleted ticket and a
//! superseded decision are not written again. On a replica whose run another device undid
//! already, only the header and the marker are restored. The migration records stay.
//!
//! A replica without a marker finds its run from the space's `migrationRun` records instead, by
//! the workspace's identity, or `decisions:<repository space id>` without a v1 workspace: the
//! latest run that is not undone (NXS-400). It undoes only a run of a v1 workspace that stopped
//! (`replaying` or `verifying`), which `run_elsewhere` tells the team to undo when the device
//! that started it is gone, and a run of decision files only, complete or stopped, which writes
//! no marker; any other run of a v1 workspace stays refused with "not marked" (decided by pm,
//! NXS-400). It is undone by the same rules; the replica has no header to restore and no marker
//! to remove, so its v1 data is not touched.

use std::fmt;

use nexus_flow_store::decisions::{self, Decision, DecisionError, DecisionFilter, NewDecision};
use nexus_flow_store::migration::lock;
use nexus_flow_store::migration::replay::{self, ReplayError};
use nexus_flow_store::migration::undo::{self as space, RunTicket};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::InitError;

use crate::marker::{self, Header};
use crate::run::Input;
use crate::v1_reader;

/// The state of an undone run.
const UNDONE: &str = "undone";
/// The states of a run that stopped before it was complete.
const STOPPED: [&str; 2] = ["replaying", "verifying"];
/// The topic of the undo's decision.
const TOPIC: &str = "migration";

/// What an undo did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undone {
    /// The run's object id.
    pub run: String,
    /// The header restored, as the marker recorded it; `None` on a replica without a marker.
    pub header: Option<Header>,
    /// The keys of the tickets it deleted, in key order.
    pub deleted: Vec<String>,
    /// The deleted tickets a member other than the move changed, in key order.
    pub changed: Vec<Changed>,
    /// The object id of the decision that supersedes the run's decisions; `None` when the run had
    /// none in force.
    pub decision: Option<String>,
}

/// A deleted ticket that a member other than the move changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    pub key: String,
    /// The id of the v1 item it was moved from.
    pub v1: String,
    /// The members that changed it, in member-id order.
    pub members: Vec<String>,
}

/// Why an undo did not finish. The replica keeps its marker.
#[derive(Debug)]
pub enum UndoError {
    /// The replica carries no marker and the space holds no run of its workspace to undo, or its
    /// header could not be restored.
    Marker(marker::Error),
    /// A v1 process holds the workspace open.
    Reader(v1_reader::Error),
    /// The device's database could not be opened.
    Open(InitError),
    /// The marker names a run the space does not hold.
    UnknownRun {
        run: String,
    },
    Replay(ReplayError),
    Decision(DecisionError),
}

impl fmt::Display for UndoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UndoError::Marker(e) => e.fmt(f),
            UndoError::Reader(e) => e.fmt(f),
            UndoError::Open(e) => e.fmt(f),
            UndoError::UnknownRun { run } => write!(
                f,
                "the marker names the run {run}, which the space does not hold: sync the space first"
            ),
            UndoError::Replay(e) => e.fmt(f),
            UndoError::Decision(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for UndoError {}

impl From<marker::Error> for UndoError {
    fn from(e: marker::Error) -> Self {
        UndoError::Marker(e)
    }
}

impl From<v1_reader::Error> for UndoError {
    fn from(e: v1_reader::Error) -> Self {
        UndoError::Reader(e)
    }
}

impl From<InitError> for UndoError {
    fn from(e: InitError) -> Self {
        UndoError::Open(e)
    }
}

impl From<ReplayError> for UndoError {
    fn from(e: ReplayError) -> Self {
        UndoError::Replay(e)
    }
}

impl From<DecisionError> for UndoError {
    fn from(e: DecisionError) -> Self {
        UndoError::Decision(e)
    }
}

/// Rolls the move of `input`'s workspace back on this replica; `decided_by` names who decided
/// the undo, in its decision.
pub async fn undo(input: &Input, decided_by: &str) -> Result<Undone, UndoError> {
    undo_by(input, Some(decided_by)).await
}

/// [`undo`], with the writer's role from its role record as who decided, when `decided_by` is
/// `None` (RFC 0003, "Writing a decision").
pub async fn undo_by(input: &Input, decided_by: Option<&str>) -> Result<Undone, UndoError> {
    let _held = lock::take(&input.data, crate::run::waiting)?;
    let marked = marker::read(&input.workspace)?;
    if marked.is_some() {
        v1_reader::refuse_in_use(&input.workspace.join(v1_reader::DB_FILE))?;
    }
    let device = opened::repository(&input.repo, &input.data, input.keys.clone()).await?;
    let run = find(&device, input, marked.as_ref()).await?;
    let mut undone = Undone {
        run: run.id.clone(),
        header: marked.as_ref().map(|m| m.header),
        deleted: Vec::new(),
        changed: Vec::new(),
        decision: None,
    };
    if run.state != UNDONE {
        let tickets = space::run_tickets(&device, &run.id).await?;
        for ticket in &tickets {
            space::delete_ticket(&device, &ticket.id).await?;
        }
        report(&mut undone, tickets);
        undone.decision = supersede(&device, &run, input, decided_by).await?;
        replay::end_run(&device, &run.id, UNDONE, &input.now, None).await?;
    }
    drop(device);
    if marked.is_some() {
        undone.header = Some(marker::undo(&input.workspace)?);
    }
    Ok(undone)
}

/// The run an undo of `input` rolls back, before it changes anything: the one the replica's
/// marker names, or without a marker the latest run of the workspace that is not undone, when an
/// undo without a marker may roll it back.
pub async fn run_to_undo(input: &Input) -> Result<replay::StoredRun, UndoError> {
    let marked = marker::read(&input.workspace)?;
    let device = opened::repository(&input.repo, &input.data, input.keys.clone()).await?;
    find(&device, input, marked.as_ref()).await
}

async fn find(
    device: &Opened,
    input: &Input,
    marked: Option<&marker::Marker>,
) -> Result<replay::StoredRun, UndoError> {
    match marked {
        Some(marked) => run_of(device, &marked.run).await,
        None => unmarked(device, input).await,
    }
}

/// The latest run of `input`'s workspace that is not undone, found by its identity: the v1
/// workspace's, or `decisions:<repository space id>` without one. A run of a v1 workspace is
/// undone without a marker only while it is stopped; a run of decision files only in any state.
async fn unmarked(device: &Opened, input: &Input) -> Result<replay::StoredRun, UndoError> {
    let (identity, files_only) = match v1_reader::V1Workspace::open(&input.workspace) {
        Ok(workspace) => (crate::run::identity(&workspace), false),
        Err(v1_reader::Error::Refused(v1_reader::Refusal::NothingToMigrate)) => {
            (crate::run::files_identity(&replay::space_id(device)?), true)
        }
        Err(e) => return Err(e.into()),
    };
    replay::runs(device, &identity)
        .await?
        .into_iter()
        .rev()
        .find(|r| r.state != UNDONE)
        .filter(|r| files_only || STOPPED.contains(&r.state.as_str()))
        .ok_or(UndoError::Marker(marker::Error::NotMarked))
}

/// The run `id`, which the marker names.
async fn run_of(device: &Opened, id: &str) -> Result<replay::StoredRun, UndoError> {
    space::run(device, id)
        .await?
        .ok_or_else(|| UndoError::UnknownRun { run: id.to_owned() })
}

/// Fills the report from the run's tickets: every one is deleted now.
fn report(undone: &mut Undone, tickets: Vec<RunTicket>) {
    for ticket in tickets {
        if !ticket.changed_by.is_empty() {
            undone.changed.push(Changed {
                key: ticket.key.clone(),
                v1: ticket.v1_id.clone(),
                members: ticket.changed_by,
            });
        }
        undone.deleted.push(ticket.key);
    }
    undone.deleted.sort();
    undone.changed.sort_by(|a, b| a.key.cmp(&b.key));
}

/// Writes the decision that supersedes every decision in force that a migration member the run
/// keeps wrote, and returns its object id; writes nothing when there is none.
async fn supersede(
    device: &Opened,
    run: &replay::StoredRun,
    input: &Input,
    decided_by: Option<&str>,
) -> Result<Option<String>, UndoError> {
    let members = &run.members;
    let current = DecisionFilter {
        current: true,
        ..DecisionFilter::default()
    };
    let moved: Vec<Decision> = decisions::list_full(device, &current)
        .await?
        .into_iter()
        .filter(|d| members.contains(&d.author))
        .collect();
    if moved.is_empty() {
        return Ok(None);
    }
    let date = input.now.get(..10).map(str::to_owned);
    let decision = decisions::add(
        device,
        NewDecision {
            title: format!("The move from v1 of {} was undone", run.workspace),
            why: "nxs migrate --undo rolled the move back, so the decisions it wrote no longer \
                  hold"
                .to_owned(),
            instead_of: "keeping the moved decisions in force after their move was undone"
                .to_owned(),
            topics: vec![TOPIC.to_owned()],
            tickets: Vec::new(),
            supersedes: moved.into_iter().map(|d| d.id).collect(),
            pr: None,
            decided_by: decided_by.map(str::to_owned),
            date,
            slug: None,
            body: None,
        },
    )
    .await?;
    Ok(Some(decision.id))
}
