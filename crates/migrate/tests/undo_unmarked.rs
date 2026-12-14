//! NXS-400: `nxs migrate --undo` on a replica without a marker (RFC 0008, "Rolling back", "A
//! second run, and a run that stopped", "The decision files"). The run is found from the space's
//! `migrationRun` record by the workspace's identity, and undone under the same rules as a marked
//! run: a run stopped on another replica, which `run_elsewhere` tells the team to undo when that
//! device is gone, and a run of decision files only, which writes no marker. A replica without a
//! marker has no header to restore, and its v1 data is not touched.

mod fixture;
mod moved_repo;
mod replay_run;

use moved_repo::{log, Repo, WORKSPACE};
use nexus_flow_migrate::command::{self, Command, CommandError};
use nexus_flow_migrate::marker;
use nexus_flow_migrate::report::probes::Surroundings;
use nexus_flow_migrate::report::{MigrationReport, ReportState};
use nexus_flow_migrate::run::{self, Started};
use nexus_flow_migrate::undo;
use nexus_flow_store::decisions::{self, DecisionFilter};
use nexus_flow_store::migration::replay;
use nexus_flow_store::opened::Opened;
use replay_run::block_on;

const DECIDED_BY: &str = "ana";
/// The title of the decision file every test repository holds.
const FILE_DECISION: &str = "The first decision";

fn command(repo: &Repo) -> Command {
    let input = repo.input();
    Command {
        dir: input.repo,
        data: input.data,
        keys: input.keys,
        from: None,
        now: input.now,
        by: input.by,
        around: Surroundings::default(),
    }
}

fn cli_undo(repo: &Repo) -> Result<MigrationReport, CommandError> {
    block_on(command::undo(&command(repo), Some(DECIDED_BY)))
}

fn state_of(device: &Opened, workspace: &str, run: &str) -> String {
    block_on(replay::runs(device, workspace))
        .unwrap()
        .into_iter()
        .find(|r| r.id == run)
        .unwrap()
        .state
}

/// The run's tickets by v1 id, and whether each is deleted.
fn tickets_of(device: &Opened, run: &str) -> Vec<(String, bool)> {
    let resumed = block_on(replay::resume(device, run)).unwrap();
    block_on(replay::moved(device, &resumed.tickets))
        .unwrap()
        .into_iter()
        .map(|(v1, t)| (v1, t.deleted))
        .collect()
}

fn current_titles(device: &Opened) -> Vec<String> {
    let current = DecisionFilter {
        current: true,
        ..DecisionFilter::default()
    };
    block_on(decisions::list_full(device, &current))
        .unwrap()
        .into_iter()
        .map(|d| d.title)
        .collect()
}

/// A run that stopped after its first ops on the replica that started it, and this device's copy
/// of the same workspace: another replica, never marked, its header as v1 left it.
fn stopped_elsewhere(test: &str) -> (Repo, String) {
    let repo = Repo::new(test, &log());
    let Started::Moving(mut stopped) = block_on(run::Migration::start(&repo.input())).unwrap()
    else {
        panic!("a first run starts");
    };
    let id = stopped.run().to_owned();
    for _ in 0..3 {
        assert!(block_on(stopped.step()).unwrap(), "the run has ops left");
    }
    drop(stopped);
    marker::undo(&repo.v1.nxs()).unwrap();
    repo.v1.write(
        "replica.toml",
        "site_id = 2\nprefix = \"k2p9\"\nreplica_uuid = \"another-replica\"\n",
    );
    (repo, id)
}

/// A repository with decision files and no v1 workspace, whose files moved in a run of their own.
fn files_only(test: &str) -> (Repo, String, String) {
    let repo = Repo::new(test, &[]);
    std::fs::remove_dir_all(repo.v1.nxs()).unwrap();
    let moved = block_on(command::migrate(&command(&repo))).unwrap();
    let identity = format!("decisions:{}", replay::space_id(&repo.device()).unwrap());
    (repo, moved.run.unwrap(), identity)
}

#[test]
fn undo_finds_a_run_stopped_on_another_replica_and_undoes_it() {
    let (repo, id) = stopped_elsewhere("unmarked-elsewhere");
    let moved = tickets_of(&repo.device(), &id);
    assert!(!moved.is_empty(), "the stopped run moved tickets");

    let undone = block_on(undo::undo(&repo.input(), DECIDED_BY)).unwrap();

    assert_eq!(undone.run, id);
    assert_eq!(undone.header, None, "this replica carried no marker");
    assert_eq!(undone.deleted.len(), moved.len());
    let device = repo.device();
    assert_eq!(state_of(&device, WORKSPACE, &id), "undone");
    assert!(tickets_of(&device, &id).iter().all(|t| t.1), "deleted");
    drop(device);
    assert!(marker::read(&repo.v1.nxs()).unwrap().is_none());
    let again = repo.migrate().unwrap();
    assert_ne!(again.run, id, "a later run starts a new run");
}

#[test]
fn cli_undo_reports_a_run_stopped_on_another_replica_undone() {
    let (repo, id) = stopped_elsewhere("unmarked-elsewhere-cli");

    let report = cli_undo(&repo).unwrap();

    assert_eq!(report.state, ReportState::Undone);
    assert_eq!(report.run.as_deref(), Some(id.as_str()));
    assert_eq!(state_of(&repo.device(), WORKSPACE, &id), "undone");
}

#[test]
fn undo_finds_a_run_of_decision_files_only_and_supersedes_its_decisions() {
    let (repo, id, identity) = files_only("unmarked-files");
    assert!(current_titles(&repo.device()).contains(&FILE_DECISION.to_owned()));

    let undone = block_on(undo::undo(&repo.input(), DECIDED_BY)).unwrap();

    assert_eq!(undone.run, id);
    assert_eq!(undone.header, None, "a run of files only has no marker");
    assert!(
        undone.decision.is_some(),
        "the moved decision is superseded"
    );
    let device = repo.device();
    assert_eq!(state_of(&device, &identity, &id), "undone");
    assert!(!current_titles(&device).contains(&FILE_DECISION.to_owned()));
    assert!(
        repo.v1
            .root()
            .join("factory/decisions/2025-01-01-NXS-1-the-first-decision.md")
            .is_file(),
        "the folder stays in git, untouched"
    );
}

#[test]
fn cli_undo_reports_a_run_of_decision_files_only_undone() {
    let (repo, id, identity) = files_only("unmarked-files-cli");

    let report = cli_undo(&repo).unwrap();

    assert_eq!(report.state, ReportState::Undone);
    assert_eq!(report.run.as_deref(), Some(id.as_str()));
    assert_eq!(report.workspace, None);
    assert_eq!(state_of(&repo.device(), &identity, &id), "undone");
}

#[test]
fn undo_without_a_marker_or_a_run_to_undo_is_refused() {
    let (repo, _, _) = files_only("unmarked-nothing");
    block_on(undo::undo(&repo.input(), DECIDED_BY)).unwrap();

    let refused = cli_undo(&repo).unwrap_err();

    assert!(
        matches!(
            refused,
            CommandError::Undo(undo::UndoError::Marker(marker::Error::NotMarked))
        ),
        "{refused:?}"
    );
}

/// A complete run of the workspace, and this device's copy of it: another replica, never marked.
fn complete_elsewhere(test: &str) -> (Repo, String) {
    let repo = Repo::new(test, &log());
    let moved = repo.migrate().unwrap();
    marker::undo(&repo.v1.nxs()).unwrap();
    repo.v1.write(
        "replica.toml",
        "site_id = 2\nprefix = \"k2p9\"\nreplica_uuid = \"another-replica\"\n",
    );
    (repo, moved.run)
}

#[test]
fn undo_refuses_a_complete_run_of_a_v1_workspace_on_a_replica_without_a_marker() {
    let (repo, id) = complete_elsewhere("unmarked-complete");

    let refused = block_on(undo::undo(&repo.input(), DECIDED_BY)).unwrap_err();

    assert!(
        matches!(refused, undo::UndoError::Marker(marker::Error::NotMarked)),
        "{refused:?}"
    );
    assert_eq!(state_of(&repo.device(), WORKSPACE, &id), "complete");
}

#[test]
fn cli_undo_refuses_a_complete_run_of_a_v1_workspace_on_a_replica_without_a_marker() {
    let (repo, id) = complete_elsewhere("unmarked-complete-cli");

    let refused = cli_undo(&repo).unwrap_err();

    assert!(
        matches!(
            refused,
            CommandError::Undo(undo::UndoError::Marker(marker::Error::NotMarked))
        ),
        "{refused:?}"
    );
    assert_eq!(state_of(&repo.device(), WORKSPACE, &id), "complete");
}
