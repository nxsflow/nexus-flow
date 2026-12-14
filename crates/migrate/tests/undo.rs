//! NXS-188: `nxs migrate --undo` rolls a move back on the replica it runs in (RFC 0008, "Rolling
//! back"): it restores the header and removes the marker, so v1 writes to the replica again; it
//! sets the run `undone` and deletes the run's tickets, with their notes, work links and
//! references, every ticket a record of the run links, a late one included; it writes one
//! decision that supersedes every decision the run wrote; and it keeps the records. Its report
//! lists the deleted tickets that a member other than a migration member changed.

mod fixture;
mod moved_repo;
mod replay_run;

use moved_repo::{insert, log, Repo, WORKSPACE};
use nexus_flow_core::store::Store;
use nexus_flow_migrate::marker;
use nexus_flow_migrate::undo::{self, UndoError};
use nexus_flow_store::decisions::{self, DecisionFilter};
use nexus_flow_store::migration::replay::{
    self, Field, MovedTickets, Outcome, Record, Replayed, TicketChange,
};
use nexus_flow_store::opened::Opened;
use nexus_flow_store::tickets::{self, NewNote, TicketUpdate};
use nxs_foundation::schema::assess_open;
use replay_run::block_on;

/// Who decides the undo, as the caller names them.
const DECIDED_BY: &str = "ana";

/// The ticket keys of the run `run`, by v1 id, and whether each is deleted.
fn tickets_of(device: &Opened, run: &str) -> Vec<(String, String, bool)> {
    let resumed = block_on(replay::resume(device, run)).unwrap();
    block_on(replay::moved(device, &resumed.tickets))
        .unwrap()
        .into_iter()
        .map(|(v1, t)| (v1, t.key, t.deleted))
        .collect()
}

fn state_of(device: &Opened, run: &str) -> String {
    block_on(replay::runs(device, WORKSPACE))
        .unwrap()
        .into_iter()
        .find(|r| r.id == run)
        .unwrap()
        .state
}

/// How many notes the tickets of the run `run` show: a deleted note is shown by none.
fn live_notes(device: &Opened, run: &str) -> usize {
    let resumed = block_on(replay::resume(device, run)).unwrap();
    block_on(replay::notes_by_ticket(device, &resumed.tickets))
        .unwrap()
        .values()
        .map(Vec::len)
        .sum()
}

#[test]
fn after_undo_a_v1_build_opens_and_writes_the_workspace() {
    // A workspace v1 itself created, so that v1 can open it again: the fixture's database and
    // signing key are written by hand, and v1 refuses both.
    let repo = Repo::new("undo-v1", &[]);
    for file in ["db.sqlite", "db.sqlite-wal", "db.sqlite-shm", "signing.key"] {
        let _ = std::fs::remove_file(repo.v1.nxs().join(file));
    }
    let db = repo.v1.db();
    let db = db.to_str().unwrap();
    drop(Store::open(db, 1).expect("v1 creates the workspace"));
    // v1 keeps one op per lamport and site; the log's memory ops share the flow ops' site.
    let flow: Vec<_> = log().into_iter().filter(|op| op.domain == "task").collect();
    insert(&repo.v1, &flow);
    let header = || {
        let conn = rusqlite::Connection::open(db).unwrap();
        let pragma =
            |name: &str| -> i64 { conn.pragma_query_value(None, name, |r| r.get(0)).unwrap() };
        (pragma("user_version"), pragma("application_id"))
    };
    let before = header();
    let moved = repo.migrate().unwrap();
    let refusal = || {
        let conn = rusqlite::Connection::open(db).unwrap();
        assess_open(&conn).unwrap().refusal()
    };
    assert!(
        refusal().is_some(),
        "every v1 binary refuses the moved workspace"
    );
    let undone = block_on(undo::undo(&repo.input(), DECIDED_BY)).unwrap();
    assert_eq!(undone.run, moved.run);
    let restored = undone.header.expect("the marker's header is restored");
    assert_eq!((restored.user_version, restored.application_id), before);
    assert_eq!(header(), before, "the header is v1's again");
    assert_eq!(refusal(), None);
    assert_eq!(marker::read(&repo.v1.nxs()).unwrap(), None);
    let mut v1 = Store::open(db, 1).expect("v1 opens the workspace again");
    v1.create_item("6j6v.cccc", "bug", "Written by v1 after the undo", "ana");
    drop(v1);
    let v1 = Store::open(db, 1).unwrap();
    assert!(v1.get_item("6j6v.cccc").unwrap().is_some());
}

#[test]
fn undo_sets_the_run_undone_deletes_its_tickets_and_notes_and_keeps_the_records() {
    let repo = Repo::new("undo-space", &log());
    let moved = repo.migrate().unwrap();
    let device = repo.device();
    let records = block_on(replay::records(&device, &moved.run)).unwrap();
    assert!(live_notes(&device, &moved.run) > 0);
    drop(device);
    let undone = block_on(undo::undo(&repo.input(), DECIDED_BY)).unwrap();
    let device = repo.device();
    assert_eq!(state_of(&device, &moved.run), "undone");
    let tickets = tickets_of(&device, &moved.run);
    assert_eq!(tickets.len(), 2);
    assert!(
        tickets.iter().all(|(_, _, deleted)| *deleted),
        "{tickets:?}"
    );
    let mut keys: Vec<String> = tickets.into_iter().map(|(_, key, _)| key).collect();
    keys.sort();
    assert_eq!(undone.deleted, keys);
    assert_eq!(
        live_notes(&device, &moved.run),
        0,
        "the notes go with their tickets"
    );
    assert_eq!(
        block_on(replay::records(&device, &moved.run)).unwrap(),
        records,
        "the records stay"
    );
}

#[test]
fn no_decision_the_run_wrote_is_in_force_after_undo() {
    let repo = Repo::new("undo-decisions", &log());
    repo.migrate().unwrap();
    let device = repo.device();
    let current = DecisionFilter {
        current: true,
        ..DecisionFilter::default()
    };
    let before = block_on(decisions::list_full(&device, &current)).unwrap();
    assert_eq!(before.len(), 3, "two memories and one file");
    drop(device);
    let undone = block_on(undo::undo(&repo.input(), DECIDED_BY)).unwrap();
    let device = repo.device();
    let after = block_on(decisions::list_full(&device, &current)).unwrap();
    assert_eq!(after.len(), 1, "only the undo's own decision: {after:?}");
    let decision = &after[0];
    assert_eq!(undone.decision.as_deref(), Some(decision.id.as_str()));
    assert_eq!(
        decision.title,
        format!("The move from v1 of {WORKSPACE} was undone")
    );
    assert_eq!(decision.decided_by, DECIDED_BY);
    let mut superseded: Vec<&str> = decision.supersedes.iter().map(|l| l.id.as_str()).collect();
    superseded.sort();
    let mut moved: Vec<&str> = before.iter().map(|d| d.id.as_str()).collect();
    moved.sort();
    assert_eq!(superseded, moved);
}

#[test]
fn the_report_lists_the_deleted_tickets_another_member_changed() {
    let repo = Repo::new("undo-changed", &log());
    let moved = repo.migrate().unwrap();
    let device = repo.device();
    let tickets = tickets_of(&device, &moved.run);
    let key = |v1: &str| tickets.iter().find(|t| t.0 == v1).unwrap().1.clone();
    block_on(tickets::update(
        &device,
        &key("6j6v.bbbb"),
        TicketUpdate {
            set: vec![("title".to_owned(), "Changed in v2".to_owned())],
            ..TicketUpdate::default()
        },
    ))
    .unwrap();
    block_on(tickets::note(
        &device,
        NewNote {
            ticket: key("6j6v.aaaa"),
            body: "A note written in v2.".to_owned(),
            reply_to: None,
        },
    ))
    .unwrap();
    drop(device);
    let undone = block_on(undo::undo(&repo.input(), DECIDED_BY)).unwrap();
    let changed: Vec<&str> = undone.changed.iter().map(|c| c.key.as_str()).collect();
    let mut expected = vec![key("6j6v.aaaa"), key("6j6v.bbbb")];
    expected.sort();
    assert_eq!(changed, expected);
    for ticket in &undone.changed {
        assert_eq!(ticket.members.len(), 1, "{ticket:?}");
        assert!(!ticket.members[0].starts_with("v1:"));
    }
}

#[test]
fn undo_deletes_a_ticket_only_a_late_record_of_the_run_links() {
    let repo = Repo::new("undo-late", &log());
    let moved = repo.migrate().unwrap();
    let device = repo.device();
    let ops = block_on(replay::runs(&device, WORKSPACE)).unwrap()[0].ops;
    // A late op, as the catch-up writes one into the complete run: its record and its ticket.
    let mut created = TicketChange::new("6j6v.dddd", "bo", "2025-03-01T00:00:00Z");
    created.create = true;
    created
        .set
        .push(("title", Field::Text("Written on another device".to_owned())));
    block_on(replay::write(
        &device,
        &mut MovedTickets::default(),
        Replayed {
            record: Record {
                run: moved.run.clone(),
                origin: "late-op-1".to_owned(),
                position: ops + 10,
                kind: "task/item/create/".to_owned(),
                item: "6j6v.dddd".to_owned(),
                author: Some("bo".to_owned()),
                wall_clock: Some("2025-03-01T00:00:00Z".to_owned()),
                lamport: 99,
                site: 2,
                key_id: None,
                sig: None,
                provenance: "unsigned".to_owned(),
                payload: None,
                outcome: Outcome::Applied,
            },
            ticket: Some("6j6v.dddd".to_owned()),
            changes: vec![created],
            notes: Vec::new(),
        },
    ))
    .unwrap();
    drop(device);
    let undone = block_on(undo::undo(&repo.input(), DECIDED_BY)).unwrap();
    let device = repo.device();
    let late = tickets_of(&device, &moved.run)
        .into_iter()
        .find(|t| t.0 == "6j6v.dddd")
        .expect("the late ticket is the run's");
    assert!(late.2, "the late ticket is deleted");
    assert!(undone.deleted.contains(&late.1));
    assert_eq!(undone.deleted.len(), 3);
}

#[test]
fn undo_refuses_a_replica_without_a_marker() {
    let repo = Repo::new("undo-twice", &log());
    repo.migrate().unwrap();
    block_on(undo::undo(&repo.input(), DECIDED_BY)).unwrap();
    let refused = block_on(undo::undo(&repo.input(), DECIDED_BY)).unwrap_err();
    assert!(
        matches!(refused, UndoError::Marker(marker::Error::NotMarked)),
        "{refused:?}"
    );
}

#[test]
fn a_second_replica_of_an_undone_run_only_restores_its_header() {
    let repo = Repo::new("undo-second", &log());
    let moved = repo.migrate().unwrap();
    let marked = marker::read(&repo.v1.nxs()).unwrap().unwrap();
    block_on(undo::undo(&repo.input(), DECIDED_BY)).unwrap();
    // The run is undone in the space; a second replica still carries its marker.
    let mut v1 = nexus_flow_migrate::v1_reader::V1Workspace::open(&repo.v1.nxs()).unwrap();
    v1.mark(&marker::Mark {
        space: marked.space,
        run: moved.run.clone(),
        migrated_at: marked.migrated_at,
        by: marked.by,
    })
    .unwrap();
    drop(v1);
    let again = block_on(undo::undo(&repo.input(), DECIDED_BY)).unwrap();
    assert_eq!(again.run, moved.run);
    assert!(again.deleted.is_empty());
    assert_eq!(again.decision, None);
    assert_eq!(marker::read(&repo.v1.nxs()).unwrap(), None);
}
