//! NXS-189: the seam's counterparts of `nxs migrate` (RFC 0008, "The library seam"):
//! `Engine::migrate` moves the repository's v1 workspace and reports the run,
//! `Engine::migrate_check` reports what the move would do and writes nothing, and
//! `Engine::migrate_undo` rolls the move back and reports it undone. `MigrateOptions` holds
//! `from`, a v1 workspace other than the repository's own.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::{block_on, options, scratch};
use nexus_flow_facade::{Engine, MigrateOptions, MigrationReportState, Options};
use nexus_flow_migrate::testing::v1_workspace;
use nexus_flow_store::space::init;

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

/// A repository with its space, a committed decision file and a v1 workspace in `.nxs/`, and the
/// engine's options.
fn repository(test: &str) -> (PathBuf, Options) {
    let base = scratch(test);
    let repo = base.join("repo");
    git(&repo, &["init", "-q", "-b", "main"]);
    std::fs::create_dir_all(repo.join("factory/decisions")).unwrap();
    std::fs::write(
        repo.join("factory/decisions/2025-01-01-NXS-1-the-first-decision.md"),
        "# 2025-01-01 · NXS-1 · The first decision\n\n- Decided by: ana\n- Why: one line\n- Instead of: the other line\n- Topics: migration\n",
    )
    .unwrap();
    std::fs::write(repo.join(".gitignore"), ".nxs/\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "Start"]);
    let options = options(&base.join("data"));
    block_on(init(&repo, &options.data, options.keys.clone())).unwrap();
    v1_workspace(&repo);
    (repo, options)
}

fn engine(repo: &Path, options: &Options) -> Engine {
    block_on(Engine::open_with(repo, options.clone())).unwrap()
}

/// Every file under `dir` with its bytes.
fn files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        out.push((entry.path(), std::fs::read(entry.path()).unwrap()));
    }
    out.sort();
    out
}

#[test]
fn migrate_moves_the_workspace_and_reports_the_complete_run() {
    let (repo, options) = repository("engine-migrate");

    let report = block_on(engine(&repo, &options).migrate(MigrateOptions::default())).unwrap();

    assert_eq!(report.state, MigrationReportState::Complete);
    assert!(report.verified);
    assert!(report.run.is_some());
    assert_eq!(report.workspace.as_ref().unwrap().path, ".nxs");
    assert_eq!(
        (
            report.counts.tickets,
            report.counts.memories,
            report.counts.decision_files
        ),
        (2, 1, 1)
    );
    assert!(
        repo.join(".nxs/migrated.toml").is_file(),
        "the workspace is marked"
    );
}

#[test]
fn migrate_check_writes_nothing_and_reports_checked() {
    let (repo, options) = repository("engine-migrate-check");
    let before = files(&repo.join(".nxs"));
    let engine = engine(&repo, &options);

    let report = block_on(engine.migrate_check(MigrateOptions::default())).unwrap();

    assert_eq!(report.state, MigrationReportState::Checked);
    assert_eq!(report.run, None);
    assert_eq!(report.counts.tickets, 2);
    assert_eq!(files(&repo.join(".nxs")), before, ".nxs/ is unchanged");
}

#[test]
fn migrate_check_after_the_move_prints_the_stored_report_as_checked() {
    let (repo, options) = repository("engine-migrate-check-moved");
    let moved = block_on(engine(&repo, &options).migrate(MigrateOptions::default())).unwrap();

    let checked =
        block_on(engine(&repo, &options).migrate_check(MigrateOptions::default())).unwrap();

    assert_eq!(checked.state, MigrationReportState::Checked);
    assert_eq!(checked.run, moved.run);
    assert_eq!(checked.counts, moved.counts);
}

#[test]
fn migrate_undo_rolls_the_move_back_and_reports_it_undone() {
    let (repo, options) = repository("engine-migrate-undo");
    let moved = block_on(engine(&repo, &options).migrate(MigrateOptions::default())).unwrap();

    let undone = block_on(engine(&repo, &options).migrate_undo(MigrateOptions::default())).unwrap();

    assert_eq!(undone.state, MigrationReportState::Undone);
    assert_eq!(undone.run, moved.run);
    assert!(
        !repo.join(".nxs/migrated.toml").exists(),
        "the marker is gone"
    );
}

#[test]
fn from_names_a_workspace_outside_the_repository() {
    let (repo, options) = repository("engine-migrate-from");
    let elsewhere = repo.parent().unwrap().join("elsewhere");
    std::fs::rename(repo.join(".nxs"), &elsewhere).unwrap();
    let from = MigrateOptions {
        from: Some(elsewhere.clone()),
    };

    let report = block_on(engine(&repo, &options).migrate(from)).unwrap();

    assert_eq!(
        report.workspace.as_ref().unwrap().path,
        elsewhere.display().to_string()
    );
    assert!(elsewhere.join("migrated.toml").is_file());
}
