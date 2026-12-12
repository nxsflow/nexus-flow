//! `nxs migrate` (RFC 0008, "The command"): moves the v1 workspace of the repository it runs in,
//! or the one `--from` names, into the repository space, checks what the move would do, or rolls
//! it back, and reports (RFC 0008, "What the move reports").
//!
//! [`migrate`] runs the move ([`crate::run`]) and reports the run from the space; a run that ends
//! now, or a catch-up, stores its report in the run's `report`, and a second run that finds the
//! move complete reports the stored one, with what lies around the workspace looked up again.
//! [`check`] reads everything the move reads and writes nothing: on a workspace with no complete
//! run it folds the ops as the move would, without writing, and counts what the move would do;
//! on a moved one it reports the stored report, with the late ops a catch-up would write as
//! `late`. [`undo`] rolls the move back ([`crate::undo`]) and reports the stored report of the
//! run it undid. Every report's `state` is the command's.
//!
//! A repository with decision files and no v1 workspace moves them in a run of its own, whose
//! report has no `workspace` (decided by the owner, NXS-393). Each refusal leaves the v1 data and
//! the space as they were, and has RFC 0008's code. A refusal with `verification_failed` carries
//! the run's whole report, in the state `verification_failed` (decided by pm, NXS-396), with its mismatches and the run's own
//! reports ([`CommandError::report`]); the report of an undo lists every deleted ticket that a
//! member other than the migration member changed as `changed_after_move` (decided by the owner,
//! NXS-394).

use std::fmt;
use std::path::PathBuf;

use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::decisions::DecisionError;
use nexus_flow_store::members::{self, MemberError};
use nexus_flow_store::migration::replay::{self, ReplayError, StoredRun};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::repo_root::{RepoRoot, RootError};
use nexus_flow_store::space::{DeviceKeys, InitError};

use crate::catch_up;
use crate::decision_files::{self, DecisionFilesError};
use crate::marker;
use crate::replay::flow::{FlowError, FlowReplay};
use crate::replay::memories::{MemoryError, MemoryReplay};
use crate::report::probes::{self, Surroundings};
use crate::report::{build, Counts, MigrationReport, Report, ReportState, WorkspaceInfo};
use crate::run::{self, Input, MigrateError, Plan, State};
use crate::undo::{self, UndoError};
use crate::v1_reader::{self, V1Op, V1Workspace};

/// The v1 workspace folder of a repository.
const WORKSPACE: &str = ".nxs";
/// The folder of a repository's decision files.
const DECISIONS: &str = "factory/decisions";
/// v1's flow and memory domains, the ops a run replays.
const RUN_DOMAINS: [&str; 2] = ["task", "fact"];

/// What the command runs with.
#[derive(Debug, Clone)]
pub struct Command {
    /// The folder it runs in, in the repository whose space the workspace moves into.
    pub dir: PathBuf,
    pub data: DataDir,
    pub keys: DeviceKeys,
    /// `--from`: a v1 workspace other than the repository's own `.nxs/`.
    pub from: Option<PathBuf>,
    /// The time it runs, RFC 3339.
    pub now: String,
    /// The binary that runs it, `nxs <version>`.
    pub by: String,
    pub around: Surroundings,
}

/// Why the command refused, or did not finish.
#[derive(Debug)]
pub enum CommandError {
    /// No `nexus-flow.toml` at or above the folder (`no_space`): run `nxs init`.
    NoSpace(RootError),
    /// The device is not an admin of the repository space (`not_admin`).
    NotAdmin,
    /// Neither a v1 workspace nor `factory/decisions/` (`nothing_to_migrate`).
    NothingToMigrate,
    /// The v1 workspace is refused, or cannot be read.
    Reader(v1_reader::Error),
    Migrate(MigrateError),
    /// Verifying the run found mismatches (`verification_failed`), with the run's whole report.
    VerificationFailed {
        error: MigrateError,
        report: Box<MigrationReport>,
    },
    Undo(UndoError),
    /// The device's database could not be opened.
    Open(InitError),
    Replay(ReplayError),
    Decision(DecisionError),
    Member(MemberError),
    DecisionFiles(DecisionFilesError),
    Flow(FlowError),
    Memory(MemoryError),
}

impl CommandError {
    /// The refusal's code, for a refusal RFC 0008 names.
    pub fn code(&self) -> Option<&'static str> {
        match self {
            CommandError::NoSpace(_) => Some("no_space"),
            CommandError::NotAdmin => Some("not_admin"),
            CommandError::NothingToMigrate => Some("nothing_to_migrate"),
            CommandError::Reader(e) | CommandError::Undo(UndoError::Reader(e)) => Some(e.code()),
            CommandError::Migrate(e) | CommandError::VerificationFailed { error: e, .. } => {
                e.code()
            }
            CommandError::Undo(UndoError::Marker(e)) => e.refusal().map(v1_reader::Refusal::code),
            CommandError::Flow(FlowError::Fold(_)) => Some("v1_fold_failed"),
            CommandError::DecisionFiles(DecisionFilesError::Invalid { .. }) => {
                Some("decision_file_invalid")
            }
            _ => None,
        }
    }

    /// The run's whole report a refusal with `verification_failed` prints beside the error; no
    /// other refusal carries one.
    pub fn report(&self) -> Option<&MigrationReport> {
        match self {
            CommandError::VerificationFailed { report, .. } => Some(report),
            _ => None,
        }
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CommandError::NoSpace(e) => write!(f, "no_space: {e}; run nxs init"),
            CommandError::NotAdmin => f.write_str(
                "not_admin: this device is not an admin of the repository space; run the move on a device that is",
            ),
            CommandError::NothingToMigrate => f.write_str(
                "nothing_to_migrate: there is neither a v1 workspace nor a factory/decisions/ folder to move",
            ),
            CommandError::Reader(e) => e.fmt(f),
            CommandError::Migrate(e) | CommandError::VerificationFailed { error: e, .. } => {
                e.fmt(f)
            }
            CommandError::Undo(e) => e.fmt(f),
            CommandError::Open(e) => e.fmt(f),
            CommandError::Replay(e) => e.fmt(f),
            CommandError::Decision(e) => e.fmt(f),
            CommandError::Member(e) => e.fmt(f),
            CommandError::DecisionFiles(e) => e.fmt(f),
            CommandError::Flow(e) => e.fmt(f),
            CommandError::Memory(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for CommandError {}

macro_rules! from {
    ($($error:ty => $variant:ident),* $(,)?) => {$(
        impl From<$error> for CommandError {
            fn from(e: $error) -> Self {
                CommandError::$variant(e)
            }
        }
    )*};
}

from! {
    v1_reader::Error => Reader,
    MigrateError => Migrate,
    UndoError => Undo,
    InitError => Open,
    ReplayError => Replay,
    DecisionError => Decision,
    MemberError => Member,
    DecisionFilesError => DecisionFiles,
    FlowError => Flow,
    MemoryError => Memory,
}

/// Where the command runs: the repository's root and the workspace it moves.
struct Target {
    root: PathBuf,
    workspace: PathBuf,
    /// The workspace as the report names it: `.nxs`, or the path `--from` gave.
    shown: String,
}

/// The repository and the workspace of `command`, refused when there is nothing to move.
fn target(command: &Command) -> Result<Target, CommandError> {
    let root = RepoRoot::find(&command.dir)
        .map_err(CommandError::NoSpace)?
        .path()
        .to_path_buf();
    let (workspace, shown) = match &command.from {
        Some(from) => (from.clone(), from.display().to_string()),
        None => (root.join(WORKSPACE), WORKSPACE.to_owned()),
    };
    let files_only = command.from.is_none() && root.join(DECISIONS).is_dir();
    if !workspace.join(v1_reader::DB_FILE).is_file() && !files_only {
        return Err(CommandError::NothingToMigrate);
    }
    Ok(Target {
        root,
        workspace,
        shown,
    })
}

fn input(command: &Command, target: &Target) -> Input {
    Input {
        repo: target.root.clone(),
        data: command.data.clone(),
        keys: command.keys.clone(),
        workspace: target.workspace.clone(),
        now: command.now.clone(),
        by: command.by.clone(),
    }
}

/// What the report says of the workspace.
fn info(workspace: &V1Workspace, shown: &str) -> WorkspaceInfo {
    WorkspaceInfo {
        path: shown.to_owned(),
        id: run::identity(workspace),
        replica: workspace.replica().replica_uuid.clone(),
        prefix: workspace.replica().prefix.clone(),
        plugin: workspace.plugin().to_owned(),
        schema: workspace.schema(),
    }
}

/// The workspace read again, with every op of its log and what lies around it; no workspace for
/// a run that moves decision files only.
struct Read {
    workspace: Option<V1Workspace>,
    ops: Vec<V1Op>,
    probes: Vec<Report>,
}

fn read(command: &Command, target: &Target) -> Result<Read, CommandError> {
    let workspace = match V1Workspace::open(&target.workspace) {
        Ok(workspace) => Some(workspace),
        Err(v1_reader::Error::Refused(v1_reader::Refusal::NothingToMigrate)) => None,
        Err(e) => return Err(e.into()),
    };
    let ops = match &workspace {
        Some(workspace) => workspace.ops()?,
        None => Vec::new(),
    };
    let probes = probes::probe(&target.root, workspace.as_ref(), &ops, &command.around)?;
    Ok(Read {
        workspace,
        ops,
        probes,
    })
}

impl Read {
    /// The identity the run of what was read has: the workspace's, or `decisions:<space id>`.
    fn identity(&self, device: &Opened) -> Result<String, CommandError> {
        Ok(match &self.workspace {
            Some(workspace) => run::identity(workspace),
            None => run::files_identity(&replay::space_id(device)?),
        })
    }

    /// What the report says of the workspace; nothing without one.
    fn info(&self, shown: &str) -> Option<WorkspaceInfo> {
        self.workspace.as_ref().map(|w| info(w, shown))
    }
}

/// The report kinds that describe what lies around the workspace, looked up again each time.
fn is_probe(report: &Report) -> bool {
    matches!(
        report,
        Report::ParkedWork { .. }
            | Report::SecondWorkingCopy { .. }
            | Report::OtherReplicas { .. }
            | Report::V1WorkspaceElsewhere { .. }
            | Report::V1Binary { .. }
            | Report::V1Service { .. }
    )
}

/// `report` with what lies around the workspace as `probes` finds it now.
fn with_probes(mut report: MigrationReport, probes: &[Report]) -> MigrationReport {
    report.reports.retain(|r| !is_probe(r));
    report.reports.extend(probes.iter().cloned());
    report.order();
    report
}

/// The run `id` of the workspace, as the space holds it.
async fn stored_run(device: &Opened, workspace: &str, id: &str) -> Result<StoredRun, CommandError> {
    replay::runs(device, workspace)
        .await?
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| {
            CommandError::Replay(ReplayError::UnknownItem {
                v1_id: id.to_owned(),
            })
        })
}

/// The report of the run `run` from the space, with the run's own reports `own`.
async fn from_space(
    device: &Opened,
    run: &StoredRun,
    read: &Read,
    shown: &str,
    own: Vec<Report>,
) -> Result<MigrationReport, CommandError> {
    let mut report = MigrationReport {
        state: ReportState::Complete,
        workspace: read.info(shown),
        space: replay::space_id(device)?,
        run: Some(run.id.clone()),
        member: Some(run.member.clone()),
        tag: build::tag(device, &run.member)
            .await
            .map_err(CommandError::Member)?,
        counts: build::counts(device, run, &read.ops).await?,
        verified: run.state == "complete",
        reports: own,
        mismatches: Vec::new(),
    };
    report.reports.extend(read.probes.iter().cloned());
    report.order();
    Ok(report)
}

/// The report the run `run` stored, with `probes` looked up again; from the space when it stored
/// none this command reads.
async fn stored(
    device: &Opened,
    run: &StoredRun,
    read: &Read,
    shown: &str,
) -> Result<MigrationReport, CommandError> {
    match run.report.as_deref().and_then(MigrationReport::from_json) {
        Some(report) => Ok(with_probes(report, &read.probes)),
        None => from_space(device, run, read, shown, Vec::new()).await,
    }
}

/// `nxs migrate`: moves, carries on or catches up, and reports.
pub async fn migrate(command: &Command) -> Result<MigrationReport, CommandError> {
    let target = target(command)?;
    let migrated = run::migrate(&input(command, &target)).await;
    let read = || read(command, &target);
    let device = || opened::repository(&target.root, &command.data, command.keys.clone());
    let migrated = match migrated {
        Ok(migrated) => migrated,
        Err(error @ MigrateError::VerificationFailed { .. }) => {
            let (read, device) = (read()?, device().await?);
            return Err(refused(&device, &read, &target.shown, error).await?);
        }
        Err(error) => return Err(error.into()),
    };
    let read = read()?;
    let device = device().await?;
    let identity = read.identity(&device)?;
    let run = stored_run(&device, &identity, &migrated.run).await?;
    let report = match migrated.state {
        State::Complete => {
            let report = from_space(&device, &run, &read, &target.shown, migrated.reports).await?;
            replay::set_report(&device, &run.id, &report.to_json()).await?;
            report
        }
        State::AlreadyComplete => MigrationReport {
            state: ReportState::AlreadyComplete,
            ..stored(&device, &run, &read, &target.shown).await?
        },
        State::CaughtUp => {
            let before = stored(&device, &run, &read, &target.shown).await?;
            let mut own: Vec<Report> = before
                .reports
                .into_iter()
                .filter(|r| !is_probe(r))
                .collect();
            own.extend(migrated.reports);
            let report = MigrationReport {
                state: ReportState::CaughtUp,
                ..from_space(&device, &run, &read, &target.shown, own).await?
            };
            replay::set_report(&device, &run.id, &report.to_json()).await?;
            report
        }
    };
    Ok(report)
}

/// The refusal `error` of the run of `read`: a refusal with `verification_failed` carries the
/// run's whole report, from the space, with the mismatches and the run's own reports it stored.
async fn refused(
    device: &Opened,
    read: &Read,
    shown: &str,
    error: MigrateError,
) -> Result<CommandError, CommandError> {
    let MigrateError::VerificationFailed { run, mismatches } = &error else {
        return Ok(error.into());
    };
    let run = stored_run(device, &read.identity(device)?, run).await?;
    let own = run
        .report
        .as_deref()
        .map(crate::verify::stored_reports)
        .unwrap_or_default();
    let mut report = from_space(device, &run, read, shown, own).await?;
    report.state = ReportState::VerificationFailed;
    report.mismatches = mismatches.clone();
    Ok(CommandError::VerificationFailed {
        error,
        report: Box::new(report),
    })
}

/// `nxs migrate --check`, through the device's database `device`: reads everything the move would
/// read, writes nothing, and reports what the move would do, or refuses as it would.
pub async fn check(command: &Command, device: &Opened) -> Result<MigrationReport, CommandError> {
    let target = target(command)?;
    let read = read(command, &target)?;
    if !members::is_admin(device).await? {
        return Err(CommandError::NotAdmin);
    }
    let ops: Vec<V1Op> = read
        .ops
        .iter()
        .filter(|op| RUN_DOMAINS.contains(&op.domain.as_str()))
        .cloned()
        .collect();
    let identity = read.identity(device)?;
    let runs = replay::runs(device, &identity).await?;
    let replica = read
        .workspace
        .as_ref()
        .map(run::replica)
        .unwrap_or_default();
    let report = match run::plan::plan(device, &runs, &replica, &ops).await? {
        Plan::Start | Plan::CarryOn(_) => dry(device, &read, &target.shown, &ops).await?,
        Plan::AlreadyComplete(run) => stored(device, &run, &read, &target.shown).await?,
        Plan::CatchUp(run, late) => {
            let mut report = stored(device, &run, &read, &target.shown).await?;
            report.counts.late = late.len() as i64;
            let pending = catch_up::pending_redactions(device, &run.id, &ops, &late).await?;
            report
                .reports
                .extend(build::redacted(device, &run.id, &pending, true).await?);
            report
        }
        Plan::Failed(run) => {
            let mismatches = run
                .report
                .as_deref()
                .and_then(crate::verify::stored_mismatches)
                .unwrap_or_default();
            let error = MigrateError::VerificationFailed {
                run: run.id,
                mismatches,
            };
            return Err(refused(device, &read, &target.shown, error).await?);
        }
    };
    Ok(MigrationReport {
        state: ReportState::Checked,
        ..report
    })
}

/// What a run of `ops`, the run's ops of `read`, would do in the space of `device`, folded without
/// writing.
async fn dry(
    device: &Opened,
    read: &Read,
    shown: &str,
    ops: &[V1Op],
) -> Result<MigrationReport, CommandError> {
    let mut flow = FlowReplay::new("", ops);
    let mut memories = MemoryReplay::new("");
    let mut counts = Counts {
        ops: ops.len() as i64,
        chat_ops_skipped: build::chat_ops(&read.ops),
        ..Counts::default()
    };
    for (position, op) in ops.iter().enumerate() {
        let position = position as i64;
        let outcome = match flow.fold(op, position).await? {
            Some(outcome) => Some(outcome),
            None => memories.fold(op, position).await?,
        };
        if let Some(outcome) = outcome {
            build::tally(&mut counts, outcome, build::is_note_add(op));
        }
    }
    counts.tickets = flow.ticket_count() as i64;
    let planned = memories.planned();
    counts.memories = planned.decisions.len() as i64;
    let files = decision_files::planned(device).await?;
    counts.decision_files = files.files.len() as i64;
    let mut reports: Vec<Report> = planned
        .forgotten
        .into_iter()
        .map(build::forgotten)
        .collect();
    reports.extend(files.unresolved.into_iter().map(build::unresolved));
    reports.extend(flow.dropped(device).await?.into_iter().map(build::dropped));
    reports.extend(read.probes.iter().cloned());
    let mut report = MigrationReport {
        state: ReportState::Checked,
        workspace: read.info(shown),
        space: replay::space_id(device)?,
        run: None,
        member: None,
        tag: None,
        counts,
        verified: false,
        reports,
        mismatches: Vec::new(),
    };
    report.order();
    Ok(report)
}

/// `nxs migrate --undo`: rolls the move back on this replica and reports the run it undid;
/// `decided_by` names who decided it, in the decision that supersedes the run's, and the writer's
/// role does when it is `None`.
pub async fn undo(
    command: &Command,
    decided_by: Option<&str>,
) -> Result<MigrationReport, CommandError> {
    let root = RepoRoot::find(&command.dir)
        .map_err(CommandError::NoSpace)?
        .path()
        .to_path_buf();
    let workspace = command.from.clone().unwrap_or_else(|| root.join(WORKSPACE));
    let target = Target {
        shown: command
            .from
            .as_ref()
            .map_or_else(|| WORKSPACE.to_owned(), |p| p.display().to_string()),
        root,
        workspace,
    };
    let before = report_before_undo(command, &target).await?;
    let undone = undo::undo_by(&input(command, &target), decided_by).await?;
    let read = read(command, &target)?;
    let mut report = match before {
        Some(report) => with_probes(report, &read.probes),
        None => {
            let device =
                opened::repository(&target.root, &command.data, command.keys.clone()).await?;
            let run = stored_run(&device, &read.identity(&device)?, &undone.run).await?;
            from_space(&device, &run, &read, &target.shown, Vec::new()).await?
        }
    };
    report.reports.extend(
        undone
            .changed
            .into_iter()
            .map(|c| Report::ChangedAfterMove {
                ticket: c.key,
                v1: c.v1,
                members: c.members,
            }),
    );
    report.order();
    Ok(MigrationReport {
        state: ReportState::Undone,
        ..report
    })
}

/// The report the run the workspace's marker names stored, before the undo changes the space.
async fn report_before_undo(
    command: &Command,
    target: &Target,
) -> Result<Option<MigrationReport>, CommandError> {
    let Some(marked) = marker::read(&target.workspace).map_err(UndoError::Marker)? else {
        return Err(CommandError::Undo(UndoError::Marker(
            marker::Error::NotMarked,
        )));
    };
    let device = opened::repository(&target.root, &command.data, command.keys.clone()).await?;
    let run = nexus_flow_store::migration::undo::run(&device, &marked.run).await?;
    Ok(run
        .and_then(|r| r.report)
        .as_deref()
        .and_then(MigrationReport::from_json))
}
