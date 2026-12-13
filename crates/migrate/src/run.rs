//! A run of the move (RFC 0008, "A second run, and a run that stopped", "Verifying"): from the v1
//! workspace on disk to a verified repository space, one change at a time.
//!
//! [`Migration::start`] reads the workspace and looks up its runs through `byWorkspace` (the
//! [`plan`]), then begins a run, carries on the one that stopped, finds the move complete, or
//! catches up the replica's late ops into the complete run ([`catch_up`]) through a migration
//! member of its own. A
//! run that stopped is never replayed from the start: every change it wrote is complete, the
//! change of each op set its `last`, and the replay's fold of the ops before it is rebuilt in
//! memory from the log ([`FlowReplay::carry_on`]). The workspace is marked before the first op.
//!
//! [`Migration::step`] writes one change at a time: each op, in v1's order, then the memories'
//! decisions, the decision files, the closed tickets' resolutions, and the run's `verifying`
//! state. Each of these after the ops skips what the space already holds, so a run stopped among
//! them carries on too. [`Migration::finish`] verifies the run ([`crate::verify`]) and ends it
//! `complete`, or `verificationFailed` with its mismatches and its own reports in the run's report.

pub(crate) mod plan;

use std::fmt;
use std::path::{Path, PathBuf};

use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::migration::lock::{self, MoveLock};
use nexus_flow_store::migration::member;
use nexus_flow_store::migration::replay::{self, ReplayError, StoredRun};
use nexus_flow_store::migration::run::{self as store_run, Begin, CarryOn, Run, RunError};
use nexus_flow_store::opened;
use nexus_flow_store::space::{DeviceKeys, InitError};
use nexus_flow_store::tickets::time;

use nexus_flow_store::members::MemberError;
use nexus_flow_store::migration::member::MigrationMemberError;

use crate::catch_up;
use crate::closed_items::{self, ClosedError};
use crate::decision_files::{self, DecisionFilesError};
use crate::marker::{self, Mark};
use crate::replay::flow::{FlowError, FlowReplay};
use crate::replay::memories::{MemoryError, MemoryReplay};
use crate::report::{build, Report};
use crate::v1_reader::{self, V1Op, V1Workspace};
use crate::verify::{self, VerifyError};

pub use crate::verify::Mismatch;
pub(crate) use plan::Plan;

/// v1's flow domain.
const FLOW: &str = "task";
/// v1's memory domain.
const MEMORY: &str = "fact";

/// What a run needs.
#[derive(Debug, Clone)]
pub struct Input {
    /// The repository the move runs in.
    pub repo: PathBuf,
    /// The device's data directory.
    pub data: DataDir,
    pub keys: DeviceKeys,
    /// The v1 workspace, a `.nxs/` folder.
    pub workspace: PathBuf,
    /// The time the run starts, RFC 3339.
    pub now: String,
    /// The binary that runs it, `nxs <version>`, as the marker records it.
    pub by: String,
}

/// The state a run reports (RFC 0008, "A second run, and a run that stopped").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// The run, new or carried on, ended verified.
    Complete,
    /// A complete run had moved every op of the replica already.
    AlreadyComplete,
    /// A complete run had moved the workspace, and the replica's late ops were caught up into it
    /// (RFC 0008, "Several devices").
    CaughtUp,
}

/// What a run did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Migrated {
    pub state: State,
    /// The run's object id.
    pub run: String,
    /// What verifying found: empty, since a run with a mismatch is refused.
    pub mismatches: Vec<Mismatch>,
    /// The late ops the catch-up kept in their records only, because v2 had changed what they
    /// change since the move, each with the late op's value as `v1` and the space's as `v2`.
    pub late_conflicts: Vec<Mismatch>,
    /// What the run reports of its own: the dropped fields, the forgotten memories, the
    /// unresolved `Supersedes:` names, the late conflicts and the notes a late redaction withheld
    /// (RFC 0008, "What the move reports").
    pub reports: Vec<Report>,
}

/// Why a run did not end complete.
#[derive(Debug)]
pub enum MigrateError {
    /// The v1 workspace is refused, or could not be read.
    Reader(v1_reader::Error),
    /// The workspace could not be marked.
    Marker(marker::Error),
    /// The device's database could not be opened.
    Open(InitError),
    /// The run's relay or migration member failed.
    Run(RunError),
    /// The space could not be read or written.
    Replay(ReplayError),
    Flow(FlowError),
    Memory(MemoryError),
    DecisionFiles(DecisionFilesError),
    Closed(ClosedError),
    Verify(VerifyError),
    /// A run of the workspace from another replica stopped before it was complete; it is carried
    /// on where it ran.
    OtherReplica {
        run: String,
        replica: String,
    },
    /// Verifying found mismatches (`verification_failed`): the run is `verificationFailed`.
    VerificationFailed {
        run: String,
        mismatches: Vec<Mismatch>,
    },
}

impl MigrateError {
    /// The refusal's code, for a refusal RFC 0008 names.
    pub fn code(&self) -> Option<&'static str> {
        match self {
            MigrateError::Reader(e) => Some(e.code()),
            MigrateError::Marker(e) => e.refusal().map(v1_reader::Refusal::code),
            MigrateError::Run(RunError::Member(MigrationMemberError::Member(
                MemberError::NotAdmin { .. },
            ))) => Some("not_admin"),
            MigrateError::Flow(FlowError::Fold(_)) => Some("v1_fold_failed"),
            MigrateError::VerificationFailed { .. } => Some("verification_failed"),
            MigrateError::OtherReplica { .. } => Some("run_elsewhere"),
            MigrateError::DecisionFiles(DecisionFilesError::Invalid { .. }) => {
                Some("decision_file_invalid")
            }
            _ => None,
        }
    }
}

impl fmt::Display for MigrateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MigrateError::Reader(e) => e.fmt(f),
            MigrateError::Marker(e) => e.fmt(f),
            MigrateError::Open(e) => e.fmt(f),
            MigrateError::Run(e) => e.fmt(f),
            MigrateError::Replay(e) => e.fmt(f),
            MigrateError::Flow(e) => e.fmt(f),
            MigrateError::Memory(e) => e.fmt(f),
            MigrateError::DecisionFiles(e) => e.fmt(f),
            MigrateError::Closed(e) => e.fmt(f),
            MigrateError::Verify(e) => e.fmt(f),
            MigrateError::OtherReplica { run, replica } => write!(
                f,
                "run_elsewhere: the run {run} of this workspace was started on another device, the replica {replica}, and has not ended; run nxs migrate on that device, or nxs migrate --undo if that device is gone"
            ),
            MigrateError::VerificationFailed { run, mismatches } => write!(
                f,
                "verifying the run {run} found {} mismatches between v1 and the space; read them, then run nxs migrate --undo or file a ticket",
                mismatches.len()
            ),
        }
    }
}

impl std::error::Error for MigrateError {}

macro_rules! from {
    ($($error:ty => $variant:ident),* $(,)?) => {$(
        impl From<$error> for MigrateError {
            fn from(e: $error) -> Self {
                MigrateError::$variant(e)
            }
        }
    )*};
}

from! {
    v1_reader::Error => Reader,
    marker::Error => Marker,
    InitError => Open,
    RunError => Run,
    ReplayError => Replay,
    FlowError => Flow,
    MemoryError => Memory,
    DecisionFilesError => DecisionFiles,
    ClosedError => Closed,
    VerifyError => Verify,
}

/// What a run writes after the ops, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Ops,
    Memories,
    DecisionFiles,
    Closed,
    Verifying,
    Written,
}

/// A run under way, one change at a time.
pub struct Migration {
    /// The move's lock on the data directory, held until the run ends.
    _lock: MoveLock,
    run: Run,
    ops: Vec<V1Op>,
    flow: FlowReplay,
    memories: MemoryReplay,
    next: usize,
    phase: Phase,
    /// What the steps after the ops report: the forgotten memories and unresolved names.
    reports: Vec<Report>,
}

/// What [`Migration::start`] found.
pub enum Started {
    /// A run to write, new or carried on.
    Moving(Box<Migration>),
    /// Nothing to write.
    Done(Migrated),
}

impl Migration {
    /// Reads the workspace, plans the run by what the space holds, and begins it, carries on the
    /// one that stopped, or finds the move complete. The workspace is marked before any op is
    /// replayed.
    pub async fn start(input: &Input) -> Result<Started, MigrateError> {
        let held = lock::take(&input.data, waiting)?;
        let mut workspace = match V1Workspace::open(&input.workspace) {
            Ok(workspace) => Some(workspace),
            Err(v1_reader::Error::Refused(v1_reader::Refusal::NothingToMigrate)) => None,
            Err(e) => return Err(e.into()),
        };
        let ops: Vec<V1Op> = match &workspace {
            Some(workspace) => workspace
                .ops()?
                .into_iter()
                .filter(|op| op.domain == FLOW || op.domain == MEMORY)
                .collect(),
            None => Vec::new(),
        };
        let (plan, space, id, new_files) = {
            let device = opened::repository(&input.repo, &input.data, input.keys.clone()).await?;
            let space = replay::space_id(&device)?;
            let id = workspace
                .as_ref()
                .map_or_else(|| files_identity(&space), identity);
            let replica = workspace.as_ref().map(replica).unwrap_or_default();
            let runs = replay::runs(&device, &id).await?;
            let named = runs.iter().map(|r| r.member.clone()).collect();
            member::discard_orphans(&device, &id, &named)
                .await
                .map_err(RunError::Member)?;
            let plan = plan::plan(&device, &runs, &replica, &ops).await?;
            let new_files = match (&workspace, &plan) {
                (None, Plan::AlreadyComplete(_)) => {
                    !decision_files::planned(&device).await?.files.is_empty()
                }
                _ => false,
            };
            (plan, space, id, new_files)
        };
        let replica = workspace.as_ref().map(replica).unwrap_or_default();
        let name = free_name(&input.data, &input.now);
        let (run, next) = match plan {
            Plan::Start => {
                let begin = Begin {
                    name,
                    workspace: id,
                    replica,
                    started_at: input.now.clone(),
                    ops: ops.len() as i64,
                };
                let run =
                    store_run::begin(&input.repo, &input.data, input.keys.clone(), begin).await?;
                mark(workspace.as_mut(), input, &space, run.run())?;
                let rebuilt = Rebuilt::new(FlowReplay::new(run.run(), &ops), run.run(), 0);
                (run, rebuilt)
            }
            Plan::CarryOn(stopped) => {
                let carry = CarryOn {
                    name,
                    run: stopped.id.clone(),
                    stopped: stopped.member.clone(),
                    workspace: id.clone(),
                };
                let run = store_run::carry_on(&input.repo, &input.data, input.keys.clone(), carry)
                    .await?;
                mark(workspace.as_mut(), input, &space, run.run())?;
                let (flow, next) = FlowReplay::carry_on(run.writer(), run.run(), &ops).await?;
                let mut rebuilt = Rebuilt::new(flow, run.run(), next as usize);
                for (position, op) in ops.iter().enumerate().take(next as usize) {
                    rebuilt.memories.rebuild(op, position as i64).await?;
                }
                (run, rebuilt)
            }
            Plan::AlreadyComplete(complete) if new_files => {
                let carry = CarryOn {
                    name,
                    run: complete.id.clone(),
                    stopped: complete.member.clone(),
                    workspace: id.clone(),
                };
                let run = store_run::carry_on(&input.repo, &input.data, input.keys.clone(), carry)
                    .await?;
                let from = replay::records(run.writer(), run.run()).await?.len() as i64;
                let moved = decision_files::move_files(run.writer(), run.run(), from).await?;
                run.end().await?;
                return Ok(Started::Done(Migrated {
                    state: State::CaughtUp,
                    run: complete.id,
                    mismatches: Vec::new(),
                    late_conflicts: Vec::new(),
                    reports: moved
                        .unresolved
                        .into_iter()
                        .map(build::unresolved)
                        .collect(),
                }));
            }
            Plan::AlreadyComplete(complete) => {
                mark(workspace.as_mut(), input, &space, &complete.id)?;
                return Ok(Started::Done(Migrated {
                    state: State::AlreadyComplete,
                    run: complete.id,
                    mismatches: Vec::new(),
                    late_conflicts: Vec::new(),
                    reports: Vec::new(),
                }));
            }
            Plan::CatchUp(complete, late) => {
                mark(workspace.as_mut(), input, &space, &complete.id)?;
                let carry = CarryOn {
                    name,
                    run: complete.id.clone(),
                    stopped: complete.member.clone(),
                    workspace: id.clone(),
                };
                let run = store_run::carry_on(&input.repo, &input.data, input.keys.clone(), carry)
                    .await?;
                let caught = catch_up::catch_up(run.writer(), run.run(), &ops, &late).await?;
                let mut reports =
                    build::late_conflicts(run.writer(), run.run(), &caught.conflicts).await?;
                reports.extend(
                    build::redacted(run.writer(), run.run(), &caught.redacted, false).await?,
                );
                let late_conflicts = caught.conflicts;
                run.end().await?;
                return Ok(Started::Done(Migrated {
                    state: State::CaughtUp,
                    run: complete.id,
                    mismatches: Vec::new(),
                    late_conflicts,
                    reports,
                }));
            }
            Plan::Failed(failed) => {
                let mismatches = failed
                    .report
                    .as_deref()
                    .and_then(verify::stored_mismatches)
                    .unwrap_or_default();
                return Err(MigrateError::VerificationFailed {
                    run: failed.id,
                    mismatches,
                });
            }
        };
        Ok(Started::Moving(Box::new(Migration {
            _lock: held,
            run,
            ops,
            flow: next.flow,
            memories: next.memories,
            next: next.next,
            phase: Phase::Ops,
            reports: Vec::new(),
        })))
    }

    /// The run's object id.
    pub fn run(&self) -> &str {
        self.run.run()
    }

    /// Writes the next change of the run, and returns `false`, writing nothing, once every change
    /// before verifying is written.
    pub async fn step(&mut self) -> Result<bool, MigrateError> {
        if self.phase == Phase::Ops && self.next >= self.ops.len() {
            self.phase = Phase::Memories;
        }
        let writer = self.run.writer();
        match self.phase {
            Phase::Ops => {
                let op = &self.ops[self.next];
                let position = self.next as i64;
                if self.flow.replay(writer, op, position).await?.is_none() {
                    self.memories.replay(writer, op, position).await?;
                }
                self.next += 1;
            }
            Phase::Memories => {
                let moved = self.memories.finish(writer, self.flow.tickets()).await?;
                self.reports
                    .extend(moved.forgotten.into_iter().map(build::forgotten));
                self.phase = Phase::DecisionFiles;
            }
            Phase::DecisionFiles => {
                let from = self.ops.len() as i64;
                let written = replay::records(writer, self.run.run())
                    .await?
                    .iter()
                    .filter(|r| r.position >= from)
                    .count() as i64;
                let moved =
                    decision_files::move_files(writer, self.run.run(), from + written).await?;
                self.reports
                    .extend(moved.unresolved.into_iter().map(build::unresolved));
                self.phase = Phase::Closed;
            }
            Phase::Closed => {
                closed_items::resolve(writer, self.flow.tickets()).await?;
                self.phase = Phase::Verifying;
            }
            Phase::Verifying => {
                replay::set_state(writer, self.run.run(), "verifying").await?;
                self.phase = Phase::Written;
            }
            Phase::Written => return Ok(false),
        }
        Ok(true)
    }

    /// Writes what is left, verifies the run, and ends it: `complete` when nothing differs, else
    /// `verificationFailed` with the mismatches in its report, which refuses the run.
    pub async fn finish(mut self) -> Result<Migrated, MigrateError> {
        while self.step().await? {}
        let run = self.run.run().to_owned();
        let writer = self.run.writer();
        let mismatches = verify::verify(writer, &run, &self.ops).await?;
        let mut reports = std::mem::take(&mut self.reports);
        reports.extend(
            self.flow
                .dropped(writer)
                .await?
                .into_iter()
                .map(build::dropped),
        );
        let state = if mismatches.is_empty() {
            "complete"
        } else {
            "verificationFailed"
        };
        let report = if mismatches.is_empty() {
            verify::report(&mismatches)
        } else {
            verify::failed_report(&mismatches, &reports)
        };
        replay::end_run(writer, &run, state, &time::now(), Some(&report)).await?;
        self.run.end().await?;
        if mismatches.is_empty() {
            Ok(Migrated {
                state: State::Complete,
                run,
                mismatches,
                late_conflicts: Vec::new(),
                reports,
            })
        } else {
            Err(MigrateError::VerificationFailed { run, mismatches })
        }
    }
}

/// The replays of a run, rebuilt up to the op to replay next.
struct Rebuilt {
    flow: FlowReplay,
    memories: MemoryReplay,
    next: usize,
}

impl Rebuilt {
    fn new(flow: FlowReplay, run: &str, next: usize) -> Rebuilt {
        Rebuilt {
            flow,
            memories: MemoryReplay::new(run),
            next,
        }
    }
}

/// Moves the workspace of `input`, carries on the run that stopped, or finds the move complete.
pub async fn migrate(input: &Input) -> Result<Migrated, MigrateError> {
    match Migration::start(input).await? {
        Started::Moving(migration) => migration.finish().await,
        Started::Done(done) => Ok(done),
    }
}

/// The v1 workspace's identity: its stream id when it is bound to one, else its `replica_uuid`.
pub(crate) fn identity(workspace: &V1Workspace) -> String {
    workspace
        .stream_id()
        .map_or_else(|| workspace.replica().replica_uuid.clone(), str::to_owned)
}

/// The `replica_uuid` and `prefix` of the replica the run reads.
pub(crate) fn replica(workspace: &V1Workspace) -> String {
    let replica = workspace.replica();
    format!("{} {}", replica.replica_uuid, replica.prefix)
}

/// The identity of a run that moves decision files only: `decisions:<repository space id>`, which
/// no v1 workspace's identity can be (decided by the owner, NXS-393).
pub(crate) fn files_identity(space: &str) -> String {
    format!("decisions:{space}")
}

/// Marks the workspace as moved by the run `run`, unless it carries a marker already; a run that
/// moves decision files only has no workspace to mark.
fn mark(
    workspace: Option<&mut V1Workspace>,
    input: &Input,
    space: &str,
    run: &str,
) -> Result<(), MigrateError> {
    let Some(workspace) = workspace else {
        return Ok(());
    };
    if marker::read(workspace.dir())?.is_some() {
        return Ok(());
    }
    workspace.mark(&Mark {
        space: space.to_owned(),
        run: run.to_owned(),
        migrated_at: input.now.clone(),
        by: input.by.clone(),
    })?;
    Ok(())
}

/// A name for the run's migration member's folder that no folder under `<data dir>/migration/`
/// has: the run's start time, with a counter when it is taken.
fn free_name(data: &DataDir, now: &str) -> String {
    let stem: String = now.chars().filter(char::is_ascii_alphanumeric).collect();
    let taken = |name: &str| {
        data.migration(name)
            .map(|path| Path::new(&path).exists())
            .unwrap_or(true)
    };
    let mut name = format!("run-{stem}");
    let mut n = 1;
    while taken(&name) {
        n += 1;
        name = format!("run-{stem}-{n}");
    }
    name
}

/// What a run says on stderr, once, while another run of this device holds the move's lock.
pub(crate) fn waiting() {
    eprintln!("waiting for another nxs migrate on this device");
}

/// The latest run, for a plan.
pub(crate) fn latest(runs: &[StoredRun]) -> Option<&StoredRun> {
    runs.iter().rev().find(|r| r.state != "undone")
}
