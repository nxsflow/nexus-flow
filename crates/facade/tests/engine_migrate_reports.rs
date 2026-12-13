//! NXS-396, with the owner's answer to NXS-394 (RFC 0008, "Rolling back", "What the move
//! reports", "The library seam"): `Engine::migrate_undo` lists every deleted ticket that a member
//! other than the migration member changed as a `changed_after_move` entry, and a refusal with
//! `verification_failed` from `Engine::migrate` or `Engine::migrate_check` carries the run's whole
//! report, its mismatches included.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    Engine, Error, MigrateOptions, MigrationReport, MigrationReportEntry, MigrationReportState,
    Options, TicketUpdate,
};
use nexus_flow_migrate::testing::{failed_verification, v1_workspace};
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

/// A repository with its space and a v1 workspace in `.nxs/`, and the engine's options.
fn repository(test: &str) -> (PathBuf, Options) {
    let base = scratch(test);
    let repo = base.join("repo");
    git(&repo, &["init", "-q", "-b", "main"]);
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

fn changed_after_move(report: &MigrationReport) -> Vec<&MigrationReportEntry> {
    report
        .reports
        .iter()
        .filter(|r| matches!(r, MigrationReportEntry::ChangedAfterMove { .. }))
        .collect()
}

#[test]
fn migrate_undo_lists_the_tickets_another_member_changed_as_changed_after_move() {
    let (repo, options) = repository("engine-migrate-changed-after-move");
    let moved = block_on(engine(&repo, &options).migrate(MigrateOptions::default())).unwrap();
    assert!(changed_after_move(&moved).is_empty());
    let device = engine(&repo, &options);
    let key = block_on(device.ticket_search("Dark mode")).unwrap()[0]
        .key
        .clone();
    block_on(device.ticket_update(
        &key,
        TicketUpdate {
            set: vec![("title".to_owned(), "Dark mode, changed in v2".to_owned())],
            ..TicketUpdate::default()
        },
    ))
    .unwrap();
    drop(device);

    let undone = block_on(engine(&repo, &options).migrate_undo(MigrateOptions::default())).unwrap();

    assert_eq!(undone.state, MigrationReportState::Undone);
    match changed_after_move(&undone).as_slice() {
        [MigrationReportEntry::ChangedAfterMove {
            ticket,
            v1,
            members,
        }] => {
            assert_eq!(ticket, &key);
            assert_eq!(v1, "6j6v.bbbb");
            assert_eq!(members.len(), 1, "{members:?}");
            assert_ne!(Some(&members[0]), moved.member.as_ref(), "not the move");
        }
        other => panic!("one changed ticket: {other:?}"),
    }
}

fn refused_report(e: Error) -> MigrationReport {
    match e {
        Error::Migrate(e) => {
            assert_eq!(e.code(), Some("verification_failed"), "{e}");
            e.report().cloned().expect("the refusal carries the report")
        }
        other => panic!("refused with {other}"),
    }
}

#[test]
fn a_verification_failed_refusal_carries_the_runs_report() {
    let (repo, options) = repository("engine-migrate-verification-failed");
    let moved = block_on(engine(&repo, &options).migrate(MigrateOptions::default())).unwrap();
    let mismatch = block_on(failed_verification(
        &repo,
        &options.data,
        options.keys.clone(),
    ));

    let checked = block_on(engine(&repo, &options).migrate_check(MigrateOptions::default()))
        .map(|_| ())
        .unwrap_err();
    let refused = block_on(engine(&repo, &options).migrate(MigrateOptions::default()))
        .map(|_| ())
        .unwrap_err();

    let report = refused_report(refused);
    assert_eq!(report.state, MigrationReportState::VerificationFailed);
    assert_eq!(report.run, moved.run);
    assert_eq!(report.counts, moved.counts);
    assert!(!report.verified);
    assert_eq!(report.mismatches, vec![mismatch]);
    assert_eq!(refused_report(checked), report);
}
