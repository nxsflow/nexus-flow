//! NXS-189: the command's report (RFC 0008, "The command", "What the move reports"): `migrate`
//! moves and reports, `check` reads everything the move would read, writes nothing and prints the
//! same report with `state` `checked`, and `undo` reports the run it rolled back; each refusal has
//! RFC 0008's code.

mod fixture;
mod moved_repo;
mod replay_run;

use std::path::{Path, PathBuf};

use fixture::Fixture;
use moved_repo::{insert, log, Repo, WORKSPACE};
use nexus_flow_migrate::command::{self, Command, CommandError};
use nexus_flow_migrate::report::probes::Surroundings;
use nexus_flow_migrate::report::{MigrationReport, Report, ReportState};
use nexus_flow_store::migration::replay;
use replay_run::block_on;

/// The command for `repo`'s own workspace, with surroundings that hold nothing.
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

fn check(repo: &Repo, command: &Command) -> Result<MigrationReport, CommandError> {
    let device = repo.device();
    block_on(command::check(command, &device))
}

/// Every file under `dir` with its length, by path.
fn files(dir: &Path) -> Vec<(PathBuf, u64)> {
    fn walk(dir: &Path, out: &mut Vec<(PathBuf, u64)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else {
                out.push((path, entry.metadata().map(|m| m.len()).unwrap_or(0)));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, &mut out);
    out.sort();
    out
}

#[test]
fn migrate_reports_the_complete_run_with_its_counts() {
    let repo = Repo::new("cmd-migrate", &log());

    let report = migrate(&command(&repo)).unwrap();

    assert_eq!(report.state, ReportState::Complete);
    assert!(report.verified);
    assert_eq!(report.workspace.as_ref().unwrap().path, ".nxs");
    assert_eq!(report.workspace.as_ref().unwrap().id, WORKSPACE);
    assert_eq!(report.workspace.as_ref().unwrap().prefix, "6j6v");
    assert_eq!(report.workspace.as_ref().unwrap().plugin, "issue-tracker");
    assert_eq!(report.workspace.as_ref().unwrap().schema, 9);
    let run = report.run.clone().expect("the run's id");
    let device = repo.device();
    let stored = block_on(replay::runs(&device, WORKSPACE)).unwrap();
    assert_eq!(stored[0].id, run);
    assert_eq!(report.member.as_deref(), Some(stored[0].member.as_str()));
    assert_eq!(report.tag.as_deref().map(str::len), Some(2));
    let c = &report.counts;
    assert_eq!(c.ops, log().len() as i64);
    assert_eq!(c.applied + c.no_effect + c.dropped + c.withheld, c.ops);
    assert!(c.applied > 0);
    assert_eq!((c.late, c.late_conflicts, c.chat_ops_skipped), (0, 0, 0));
    assert_eq!(
        (c.tickets, c.notes, c.memories, c.decision_files),
        (2, 1, 2, 1)
    );
    assert!(report.mismatches.is_empty());
    assert!(report
        .reports
        .contains(&Report::V1Service { registered: false }));
}

#[test]
fn a_run_that_mints_no_ticket_reports_its_members_tag() {
    let repo = Repo::new("cmd-no-ticket", &[]);

    let report = migrate(&command(&repo)).unwrap();

    assert_eq!(report.state, ReportState::Complete);
    assert_eq!(report.counts.tickets, 0);
    assert_eq!(
        report.tag.as_deref().map(str::len),
        Some(2),
        "the migration member always holds a free ticket tag (RFC 0008, step 3)"
    );
}

#[test]
fn the_run_stores_its_report_and_a_second_migrate_reports_it_already_complete() {
    let repo = Repo::new("cmd-again", &log());
    let first = migrate(&command(&repo)).unwrap();

    let second = migrate(&command(&repo)).unwrap();

    let device = repo.device();
    let stored = block_on(replay::runs(&device, WORKSPACE)).unwrap();
    let kept = MigrationReport::from_json(stored[0].report.as_deref().unwrap()).unwrap();
    assert_eq!(kept, first, "the run keeps the report it printed");
    assert_eq!(
        second,
        MigrationReport {
            state: ReportState::AlreadyComplete,
            ..first
        }
    );
}

#[test]
fn check_writes_nothing_and_counts_what_the_move_would_do() {
    let repo = Repo::new("cmd-check", &log());
    let command = command(&repo);
    let device = repo.device();
    let nxs_before = files(&repo.v1.nxs());
    let data_before: Vec<PathBuf> = files(repo.data.root()).into_iter().map(|f| f.0).collect();

    let checked = block_on(command::check(&command, &device)).unwrap();

    assert_eq!(files(&repo.v1.nxs()), nxs_before, ".nxs/ is unchanged");
    let data_after: Vec<PathBuf> = files(repo.data.root()).into_iter().map(|f| f.0).collect();
    assert_eq!(data_after, data_before, "the data directory gains no file");
    assert!(block_on(replay::runs(&device, WORKSPACE))
        .unwrap()
        .is_empty());
    drop(device);
    assert_eq!(checked.state, ReportState::Checked);
    assert_eq!((checked.run.as_deref(), checked.verified), (None, false));
    let moved = migrate(&command).unwrap();
    assert_eq!(
        checked.counts, moved.counts,
        "check counts what the move does"
    );
    assert_eq!(checked.reports, moved.reports);
}

#[test]
fn check_on_a_moved_workspace_prints_the_stored_report_as_checked() {
    let repo = Repo::new("cmd-check-moved", &log());
    let command = command(&repo);
    let moved = migrate(&command).unwrap();

    let checked = check(&repo, &command).unwrap();

    assert_eq!(
        checked,
        MigrationReport {
            state: ReportState::Checked,
            ..moved
        }
    );
}

#[test]
fn check_on_a_moved_workspace_counts_the_late_ops_it_would_catch_up() {
    let repo = Repo::new("cmd-check-late", &log());
    let command = command(&repo);
    migrate(&command).unwrap();
    let mut flow = nexus_flow_core::store::Store::open_in_memory(1);
    flow.set_wall_clock("2025-03-01T00:00:00Z");
    flow.create_item("6j6v.cccc", "bug", "Late", "ana");
    let late = flow.export();
    insert(&repo.v1, &late);

    let checked = check(&repo, &command).unwrap();

    assert_eq!(checked.state, ReportState::Checked);
    assert_eq!(checked.counts.late, late.len() as i64);
}

#[test]
fn undo_reports_the_run_it_rolled_back_as_undone() {
    let repo = Repo::new("cmd-undo", &log());
    let command = command(&repo);
    let moved = migrate(&command).unwrap();

    let undone = block_on(command::undo(&command, Some("ana"))).unwrap();

    assert_eq!(undone.state, ReportState::Undone);
    assert_eq!(undone.run, moved.run);
    assert_eq!(undone.counts, moved.counts);
}

#[test]
fn from_moves_the_workspace_it_names() {
    let repo = Repo::new("cmd-from", &[]);
    let other = Fixture::v1();
    other.write(
        "replica.toml",
        "site_id = 1\nprefix = \"k2p9\"\nreplica_uuid = \"other-replica\"\n",
    );
    other.remove("sync.toml");
    insert(&other, &log());
    let command = Command {
        from: Some(other.nxs()),
        ..command(&repo)
    };

    let report = migrate(&command).unwrap();

    assert_eq!(
        report.workspace.as_ref().unwrap().path,
        other.nxs().display().to_string()
    );
    assert_eq!(report.workspace.as_ref().unwrap().prefix, "k2p9");
    assert_eq!(report.workspace.as_ref().unwrap().id, "other-replica");
    assert_eq!(report.counts.tickets, 2);
}

#[test]
fn a_folder_without_nexus_flow_toml_is_refused_with_no_space() {
    let empty = Fixture::empty();
    let repo = Repo::new("cmd-no-space", &[]);
    let command = Command {
        dir: empty.root().to_path_buf(),
        ..command(&repo)
    };

    let error = migrate(&command).unwrap_err();

    assert_eq!(error.code(), Some("no_space"), "{error}");
}

#[test]
fn neither_a_workspace_nor_decision_files_is_refused_with_nothing_to_migrate() {
    let repo = Repo::new("cmd-nothing", &[]);
    std::fs::remove_dir_all(repo.v1.nxs()).unwrap();
    std::fs::remove_dir_all(repo.v1.root().join("factory/decisions")).unwrap();
    let command = command(&repo);

    let moved = migrate(&command).unwrap_err();
    let checked = check(&repo, &command).unwrap_err();

    assert_eq!(moved.code(), Some("nothing_to_migrate"), "{moved}");
    assert_eq!(checked.code(), Some("nothing_to_migrate"), "{checked}");
}

#[test]
fn a_workspace_that_cannot_be_read_is_refused_with_v1_unreadable() {
    let repo = Repo::new("cmd-unreadable", &[]);
    repo.v1.write("replica.toml", "site_id = [");
    let command = command(&repo);

    let moved = migrate(&command).unwrap_err();
    let checked = check(&repo, &command).unwrap_err();

    assert_eq!(moved.code(), Some("v1_unreadable"), "{moved}");
    assert_eq!(checked.code(), Some("v1_unreadable"), "{checked}");
}

#[test]
fn a_refused_workspace_has_the_readers_code_in_check_too() {
    let repo = Repo::new("cmd-plugin", &[]);
    repo.v1
        .write("config.toml", "[flow]\nplugin = \"personal-todo\"\n");

    let checked = check(&repo, &command(&repo)).unwrap_err();

    assert_eq!(checked.code(), Some("unsupported_plugin"), "{checked}");
}

/// NXS-389: a check writes nothing, so it takes no lock: it reads while a run of this device holds
/// the move's lock.
#[test]
fn a_check_takes_no_lock() {
    let repo = Repo::new("cmd-check-no-lock", &log());
    let held =
        nexus_flow_store::migration::lock::take(&repo.data, || panic!("nothing holds it")).unwrap();

    let checked = check(&repo, &command(&repo));

    assert!(checked.is_ok(), "{checked:?}");
    drop(held);
}
