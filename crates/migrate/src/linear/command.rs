//! `nxs migrate --from-linear <snapshot> --tag <tag>` (NXS-427): the dry run and the import.
//!
//! [`check`] reads the snapshot, the repository space and the base branch's commits, computes the
//! import ([`super::plan`]) and reports it with `state` `checked`, writing nothing. It reads only
//! the local copy, so it needs no relay. [`import`] computes the same, refuses before it writes
//! anything, and then writes through a member of its own, with the tag the owner chose, over a
//! relay on loopback in this process (`nexus_flow_store::migration::linear::begin`): the tickets
//! in Linear number order, then each ticket's edges and work links, then the notes, one change
//! each. A run that stops leaves only whole changes, and running it again writes what is still
//! missing. The move's lock keeps two runs of this device apart.

use std::fmt;
use std::path::PathBuf;

use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::members::MemberError;
use nexus_flow_store::migration::closed::{self, Base};
use nexus_flow_store::migration::linear::{self as store, Held, ImportRunError, LinearError};
use nexus_flow_store::migration::lock;
use nexus_flow_store::migration::member::MigrationMemberError;
use nexus_flow_store::migration::run::RunError;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::repo_root::{RepoRoot, RootError};
use nexus_flow_store::space::{DeviceKeys, InitError};

use super::plan::{plan, Plan, PlanError};
use super::report::{ImportReport, ImportState};
use super::snapshot::{self, Snapshot, SnapshotError};

/// What the command runs with.
#[derive(Debug, Clone)]
pub struct LinearCommand {
    /// The folder it runs in, in the repository whose space the tickets are imported into.
    pub dir: PathBuf,
    pub data: DataDir,
    pub keys: DeviceKeys,
    /// The snapshot `cargo xtask linear-export` wrote.
    pub snapshot: PathBuf,
    /// `--tag`: the tag the keys are minted with.
    pub tag: String,
}

/// Why the command refused, or did not finish. A refusal writes nothing.
#[derive(Debug)]
pub enum LinearCommandError {
    /// No `nexus-flow.toml` at or above the folder (`no_space`): run `nxs init`.
    NoSpace(RootError),
    /// The snapshot cannot be read, or is of another format or version (`snapshot_invalid`).
    Snapshot(SnapshotError),
    /// The checkout's base branch cannot be read from git, so no commit can be found (`no_git`).
    NoGit,
    /// The tag or a key refuses the import.
    Plan(PlanError),
    /// The device is not an admin of the repository space (`not_admin`).
    NotAdmin,
    /// The device's database could not be opened.
    Open(InitError),
    /// The space could not be read or written.
    Space(LinearError),
    /// The import member or its relay failed.
    Run(ImportRunError),
}

impl LinearCommandError {
    /// The refusal's code, for a refusal it names.
    pub fn code(&self) -> Option<&'static str> {
        match self {
            LinearCommandError::NoSpace(_) => Some("no_space"),
            LinearCommandError::Snapshot(_) => Some("snapshot_invalid"),
            LinearCommandError::NoGit => Some("no_git"),
            LinearCommandError::Plan(e) => Some(e.code()),
            LinearCommandError::NotAdmin => Some("not_admin"),
            LinearCommandError::Open(_)
            | LinearCommandError::Space(_)
            | LinearCommandError::Run(_) => None,
        }
    }
}

impl fmt::Display for LinearCommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LinearCommandError::NoSpace(e) => write!(f, "no_space: {e}; run nxs init"),
            LinearCommandError::Snapshot(e) => write!(f, "snapshot_invalid: {e}"),
            LinearCommandError::NoGit => f.write_str(
                "no_git: the import cannot read the base branch from the checkout's git, so it cannot find the work of done tickets",
            ),
            LinearCommandError::Plan(e) => write!(f, "{}: {e}", e.code()),
            LinearCommandError::NotAdmin => f.write_str(
                "not_admin: this device is not an admin of the repository space; run the import on a device that is",
            ),
            LinearCommandError::Open(e) => e.fmt(f),
            LinearCommandError::Space(e) => e.fmt(f),
            LinearCommandError::Run(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for LinearCommandError {}

impl From<LinearError> for LinearCommandError {
    fn from(e: LinearError) -> Self {
        LinearCommandError::Space(e)
    }
}

impl From<InitError> for LinearCommandError {
    fn from(e: InitError) -> Self {
        LinearCommandError::Open(e)
    }
}

impl From<ImportRunError> for LinearCommandError {
    fn from(e: ImportRunError) -> Self {
        let not_admin = matches!(
            &e,
            ImportRunError::Run(RunError::Member(MigrationMemberError::Member(
                MemberError::NotAdmin { .. }
            )))
        );
        if not_admin {
            LinearCommandError::NotAdmin
        } else {
            LinearCommandError::Run(e)
        }
    }
}

/// What the snapshot names an import member's folder and its earlier members by: `linear:` and
/// the team's key.
fn source(snapshot: &Snapshot) -> String {
    format!("linear:{}", snapshot.team.key)
}

/// The snapshot, the repository's root, and the plan read through `device`.
async fn planned(
    command: &LinearCommand,
    device: &Opened,
) -> Result<(Snapshot, Plan), LinearCommandError> {
    let snapshot = snapshot::read(&command.snapshot).map_err(LinearCommandError::Snapshot)?;
    let base: Base = closed::base(device).ok_or(LinearCommandError::NoGit)?;
    let held = read_held(device, &snapshot, &command.tag).await?;
    let plan = plan(&snapshot, &command.tag, &base, &held).map_err(LinearCommandError::Plan)?;
    Ok((snapshot, plan))
}

/// What the space holds of the snapshot's tickets and of the keys the import would mint.
async fn read_held(
    device: &Opened,
    snapshot: &Snapshot,
    tag: &str,
) -> Result<Held, LinearCommandError> {
    let identifiers: Vec<String> = snapshot
        .issues
        .iter()
        .map(|i| i.identifier.clone())
        .collect();
    let keys: Vec<String> = snapshot
        .issues
        .iter()
        .map(|i| format!("{tag}.{}", i.number))
        .collect();
    Ok(store::held(device, &identifiers, &keys, tag).await?)
}

/// Reports what the import would write, read through `device`, and writes nothing.
pub async fn check(
    command: &LinearCommand,
    device: &Opened,
) -> Result<ImportReport, LinearCommandError> {
    RepoRoot::find(&command.dir).map_err(LinearCommandError::NoSpace)?;
    let (_, plan) = planned(command, device).await?;
    Ok(plan.report)
}

/// Imports the snapshot and reports what it wrote.
pub async fn import(command: &LinearCommand) -> Result<ImportReport, LinearCommandError> {
    let root = RepoRoot::find(&command.dir)
        .map_err(LinearCommandError::NoSpace)?
        .path()
        .to_path_buf();
    let _lock = lock::take(&command.data, || {
        eprintln!("nxs migrate waits for another run on this device to finish");
    })?;
    let (snapshot, plan) = {
        let device = opened::repository(&root, &command.data, command.keys.clone()).await?;
        planned(command, &device).await?
    };
    let identifiers: Vec<String> = snapshot
        .issues
        .iter()
        .map(|i| i.identifier.clone())
        .collect();
    let name = format!("linear-{}", std::process::id());
    let run = store::begin(
        &root,
        &command.data,
        command.keys.clone(),
        &name,
        &source(&snapshot),
        &command.tag,
    )
    .await?;
    let written = write(run.writer(), &plan).await;
    let ended = run.end(&identifiers).await;
    written?;
    ended?;
    Ok(ImportReport {
        state: ImportState::Imported,
        ..plan.report
    })
}

/// Writes `plan` through `writer`, one change at a time.
async fn write(writer: &Opened, plan: &Plan) -> Result<(), LinearCommandError> {
    for ticket in &plan.tickets {
        store::create(writer, ticket).await?;
    }
    for link in &plan.links {
        store::link(writer, link).await?;
    }
    for work in &plan.works {
        store::work(writer, work).await?;
    }
    for note in &plan.notes {
        store::note(writer, note).await?;
    }
    Ok(())
}
