//! NXS-396, with the owner's answer to NXS-394 (RFC 0008, "Rolling back", "What the move
//! reports"): the report of `nxs migrate --undo` lists every deleted ticket that a member other
//! than the migration member changed, as `changed_after_move` with its v2 key, its v1 id and the
//! members, and only an undo lists them; a refusal with `verification_failed` carries the run's
//! whole report, its mismatches and the run's own reports included, in `--check` as in the move.

mod fixture;
mod moved_repo;
mod replay_run;

use moved_repo::{log, Repo};
use nexus_flow_core::model::{EdgeKind, MergeStrategy};
use nexus_flow_core::store::Store;
use nexus_flow_migrate::command::{self, Command, CommandError};
use nexus_flow_migrate::report::probes::Surroundings;
use nexus_flow_migrate::report::{MigrationReport, Report, ReportState};
use nexus_flow_migrate::run::Mismatch;
use nexus_flow_store::migration::replay;
use nexus_flow_store::opened::Opened;
use nexus_flow_store::sync;
use nexus_flow_store::tickets::{self, TicketUpdate};
use nexus_memory::store::MemoryStore;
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

/// The key of the ticket the run `run` wrote for the v1 item `v1`.
fn key_of(device: &Opened, run: &str, v1: &str) -> String {
    let resumed = block_on(replay::resume(device, run)).unwrap();
    block_on(replay::moved(device, &resumed.tickets)).unwrap()[v1]
        .key
        .clone()
}

fn retitle(device: &Opened, key: &str, title: &str) {
    block_on(tickets::update(
        device,
        key,
        TicketUpdate {
            set: vec![("title".to_owned(), title.to_owned())],
            ..TicketUpdate::default()
        },
    ))
    .unwrap();
}

fn changed_after_move(report: &MigrationReport) -> Vec<Report> {
    report
        .reports
        .iter()
        .filter(|r| matches!(r, Report::ChangedAfterMove { .. }))
        .cloned()
        .collect()
}

#[test]
fn undo_lists_each_deleted_ticket_another_member_changed_as_changed_after_move() {
    let repo = Repo::new("reports-undo-changed", &log());
    let moved = block_on(command::migrate(&command(&repo))).unwrap();
    assert!(
        changed_after_move(&moved).is_empty(),
        "only an undo lists changed tickets"
    );
    let run = moved.run.clone().unwrap();
    let device = repo.device();
    let member = block_on(sync::report(&device)).unwrap().member.unwrap();
    let key = key_of(&device, &run, "6j6v.bbbb");
    retitle(&device, &key, "Changed in v2");
    drop(device);

    let undone = block_on(command::undo(&command(&repo), Some("ana"))).unwrap();

    assert_eq!(undone.state, ReportState::Undone);
    assert_eq!(
        changed_after_move(&undone),
        vec![Report::ChangedAfterMove {
            ticket: key,
            v1: "6j6v.bbbb".to_owned(),
            members: vec![member],
        }]
    );
    let json: serde_json::Value = serde_json::from_str(&undone.to_json()).unwrap();
    let entry = json["reports"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == "changed_after_move")
        .unwrap();
    assert_eq!(
        entry.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["kind", "members", "ticket", "v1"],
        "{entry}"
    );
    let mut ordered = undone.clone();
    ordered.order();
    assert_eq!(ordered.reports, undone.reports, "ordered like every entry");
}

/// The log of `log()`, whose second item also held a custom field, which the run reports as
/// `dropped`.
fn log_with_a_dropped_field() -> Vec<nexus_flow_core::model::Op> {
    let mut flow = Store::open_in_memory(1);
    flow.set_wall_clock("2025-01-01T00:00:00Z");
    flow.create_item("6j6v.aaaa", "bug", "Crash on start", "ana");
    flow.create_item("6j6v.bbbb", "feature", "Dark mode", "bo");
    flow.add_edge("6j6v.bbbb", "6j6v.aaaa", EdgeKind::Dep, "bo");
    flow.add_label("6j6v.aaaa", "ui", "ana");
    flow.add_note("6j6v.aaaa", "Seen on Linux.", "bo");
    flow.set_field("6j6v.aaaa", "status", Some("closed".to_owned()), "ana");
    flow.set_custom_field_merge(
        "6j6v.bbbb",
        "severity",
        Some("high".into()),
        "bo",
        MergeStrategy::Lww,
    );
    let mut memory = MemoryStore::open_in_memory(1);
    memory.set_wall_clock("2025-02-01T00:00:00Z");
    memory.remember("auth", "Tokens expire after an hour.", "ana");
    memory.remember("style", "Short sentences.", "bo");
    let mut ops = flow.export();
    ops.extend(memory.export());
    ops
}

/// A run whose verifying finds the title of `6j6v.bbbb` changed in v2, and its object id. The
/// move completes, so the device holds every change of the run; the title changes on the device,
/// the run is set back to `verifying`, and the run carried on verifies again and fails. A carried
/// run waits for the device's copy before it writes, so the change is there.
fn failed_run(repo: &Repo) -> String {
    let moved = block_on(command::migrate(&command(repo))).unwrap();
    let id = moved.run.unwrap();
    let device = repo.device();
    retitle(&device, &key_of(&device, &id, "6j6v.bbbb"), "Changed in v2");
    block_on(replay::set_state(&device, &id, "verifying")).unwrap();
    drop(device);
    let refused = repo.migrate().unwrap_err();
    assert_eq!(refused.code(), Some("verification_failed"), "{refused}");
    id
}

fn refused_report(refused: &CommandError) -> MigrationReport {
    assert_eq!(refused.code(), Some("verification_failed"), "{refused}");
    refused
        .report()
        .cloned()
        .expect("a verification_failed refusal carries the run's report")
}

#[test]
fn a_verification_failed_refusal_carries_the_runs_whole_report() {
    let repo = Repo::new("reports-verification-failed", &log_with_a_dropped_field());
    let run = failed_run(&repo);

    let moved = block_on(command::migrate(&command(&repo))).unwrap_err();
    let checked = block_on(command::check(&command(&repo), &repo.device())).unwrap_err();

    let report = refused_report(&moved);
    assert_eq!(report.state, ReportState::VerificationFailed);
    assert_eq!(report.run.as_deref(), Some(run.as_str()));
    assert!(report.member.is_some());
    assert!(report.tag.is_some());
    assert!(!report.verified);
    assert_eq!(report.counts.tickets, 2);
    assert_eq!(
        report.mismatches,
        vec![Mismatch {
            kind: "ticket".to_owned(),
            item: "6j6v.bbbb".to_owned(),
            field: "title".to_owned(),
            v1: Some("Dark mode".to_owned()),
            v2: Some("Changed in v2".to_owned()),
        }]
    );
    assert!(
        report
            .reports
            .iter()
            .any(|r| matches!(r, Report::Dropped { field, .. } if field == "severity")),
        "the run's own reports stay in its report: {:?}",
        report.reports
    );
    assert_eq!(refused_report(&checked), report, "--check refuses alike");
    assert!(
        moved.to_string().contains("1 mismatches"),
        "the message stays: {moved}"
    );
}
