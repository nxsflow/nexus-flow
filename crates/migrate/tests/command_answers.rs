//! NXS-189, with the owner's answers to NXS-391, NXS-392 and NXS-393 (RFC 0008, "A second run,
//! and a run that stopped", "The decision files"): a stopped run from another replica is refused
//! with `run_elsewhere` and nothing is written; a decision file RFC 0003 would not take stops the
//! move with `decision_file_invalid`, the run stays `replaying` and is carried on once the file is
//! fixed; and a repository with decision files and no v1 workspace moves them in a run of its own.

mod fixture;
mod moved_repo;
mod replay_run;

use fixture::Fixture;
use moved_repo::{git, insert, log, Repo, WORKSPACE};
use nexus_flow_migrate::command::{self, Command, CommandError};
use nexus_flow_migrate::report::probes::Surroundings;
use nexus_flow_migrate::report::{MigrationReport, ReportState};
use nexus_flow_migrate::run::{self, Started};
use nexus_flow_store::migration::replay;
use replay_run::block_on;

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

fn migrate(command: &Command) -> Result<MigrationReport, CommandError> {
    block_on(command::migrate(command))
}

/// Writes `text` as the decision file `name` and commits it on `main`.
fn commit_file(repo: &Repo, name: &str, text: &str) {
    let root = repo.v1.root();
    std::fs::write(root.join("factory/decisions").join(name), text).unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", name]);
}

fn decision(title: &str) -> String {
    format!(
        "# 2025-02-01 · NXS-2 · {title}\n\n- Decided by: ana\n- Why: one line\n- Instead of: the other line\n- Topics: migration\n"
    )
}

#[test]
fn a_stopped_run_from_another_replica_is_refused_with_run_elsewhere_and_nothing_is_written() {
    let repo = Repo::new("answers-elsewhere", &log());
    let Started::Moving(stopped) = block_on(run::Migration::start(&repo.input())).unwrap() else {
        panic!("a first run starts");
    };
    let id = stopped.run().to_owned();
    drop(stopped);
    // The same workspace, read from another replica: another device's copy of it.
    repo.v1.write(
        "replica.toml",
        "site_id = 2\nprefix = \"k2p9\"\nreplica_uuid = \"another-replica\"\n",
    );
    let before = block_on(replay::runs(&repo.device(), WORKSPACE)).unwrap();

    let moved = migrate(&command(&repo)).unwrap_err();
    let checked = block_on(command::check(&command(&repo), &repo.device())).unwrap_err();

    assert_eq!(moved.code(), Some("run_elsewhere"), "{moved}");
    assert_eq!(checked.code(), Some("run_elsewhere"), "{checked}");
    let message = moved.to_string();
    assert!(
        message.contains("0b5d6c1e-replica"),
        "names the device's replica: {message}"
    );
    assert!(message.contains("nxs migrate --undo"), "{message}");
    let after = block_on(replay::runs(&repo.device(), WORKSPACE)).unwrap();
    assert_eq!(after, before, "nothing is written");
    assert_eq!(after[0].id, id);
}

#[test]
fn a_decision_file_rfc_0003_would_not_take_stops_the_move_until_it_is_fixed() {
    let repo = Repo::new("answers-invalid-file", &log());
    commit_file(&repo, "2025-02-01-NXS-2-broken.md", "no heading at all\n");

    let refused = migrate(&command(&repo)).unwrap_err();

    assert_eq!(refused.code(), Some("decision_file_invalid"), "{refused}");
    let message = refused.to_string();
    assert!(
        message.contains("factory/decisions/2025-02-01-NXS-2-broken.md"),
        "{message}"
    );
    assert!(
        !message.contains("no heading at all"),
        "never the contents: {message}"
    );
    let runs = block_on(replay::runs(&repo.device(), WORKSPACE)).unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].state, "replaying", "the run stays replaying");

    commit_file(&repo, "2025-02-01-NXS-2-broken.md", &decision("Fixed"));
    let moved = migrate(&command(&repo)).unwrap();

    assert_eq!(moved.state, ReportState::Complete);
    assert_eq!(
        moved.run.as_deref(),
        Some(runs[0].id.as_str()),
        "the run is carried on"
    );
    assert_eq!(moved.counts.decision_files, 2);
}

#[test]
fn decision_files_without_a_workspace_move_in_a_run_of_their_own() {
    let repo = Repo::new("answers-files-only", &[]);
    std::fs::remove_dir_all(repo.v1.nxs()).unwrap();
    let space = replay::space_id(&repo.device()).unwrap();
    let identity = format!("decisions:{space}");

    let checked = block_on(command::check(&command(&repo), &repo.device())).unwrap();
    let moved = migrate(&command(&repo)).unwrap();

    assert_eq!(checked.state, ReportState::Checked);
    assert_eq!(checked.workspace, None);
    assert_eq!(checked.counts.decision_files, 1);
    assert_eq!(moved.state, ReportState::Complete);
    assert!(moved.verified);
    assert_eq!(moved.workspace, None);
    assert_eq!(
        (
            moved.counts.ops,
            moved.counts.memories,
            moved.counts.tickets
        ),
        (0, 0, 0)
    );
    assert_eq!(moved.counts.decision_files, 1);
    let runs = block_on(replay::runs(&repo.device(), &identity)).unwrap();
    assert_eq!(
        runs.len(),
        1,
        "byWorkspace finds the run by decisions:<space id>"
    );
    assert_eq!(runs[0].replica, "");
    assert_eq!(moved.run.as_deref(), Some(runs[0].id.as_str()));
    let json = moved.to_json();
    assert!(json.contains(r#""workspace":null"#), "{json}");
}

#[test]
fn a_later_run_moves_only_the_decision_files_merged_since() {
    let repo = Repo::new("answers-files-later", &[]);
    std::fs::remove_dir_all(repo.v1.nxs()).unwrap();
    let first = migrate(&command(&repo)).unwrap();
    let again = migrate(&command(&repo)).unwrap();
    commit_file(
        &repo,
        "2025-02-01-NXS-2-a-later-decision.md",
        &decision("A later decision"),
    );

    let later = migrate(&command(&repo)).unwrap();

    assert_eq!(again.state, ReportState::AlreadyComplete);
    assert_eq!(later.state, ReportState::CaughtUp);
    assert_eq!(later.run, first.run, "the files join the run");
    assert_eq!(later.counts.decision_files, 2);
}

#[test]
fn a_v1_workspace_that_turns_up_later_gets_its_own_run_and_moves_no_file_again() {
    let repo = Repo::new("answers-files-then-v1", &[]);
    std::fs::remove_dir_all(repo.v1.nxs()).unwrap();
    let files = migrate(&command(&repo)).unwrap();
    let other = Fixture::v1();
    insert(&other, &log());

    let moved = migrate(&Command {
        from: Some(other.nxs()),
        ..command(&repo)
    })
    .unwrap();

    assert_eq!(moved.state, ReportState::Complete);
    assert_ne!(moved.run, files.run, "a run of its own");
    assert_eq!(
        moved.counts.decision_files, 0,
        "the file already has its record"
    );
    assert_eq!(moved.counts.tickets, 2);
}
