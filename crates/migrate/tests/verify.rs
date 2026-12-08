//! NXS-186: verifying checks every note against v1's log and every op's record, its payload and
//! its signature (RFC 0008, "Verifying"). A note whose text differs shows as a v1 note the space
//! lacks and a space note v1 lacks; an op whose record holds other bytes, a second record of an op,
//! and a record whose signature does not check against its payload are each a mismatch.

mod fixture;
mod moved_repo;
mod replay_run;

use moved_repo::{log, Repo};
use nexus_flow_migrate::v1_reader::{V1Op, V1Workspace};
use nexus_flow_migrate::verify::{self, Mismatch, KIND_NOTE, KIND_RECORD};
use nexus_flow_store::migration::replay::{self, MovedTickets, Outcome, Record, Replayed};
use replay_run::block_on;

/// The ops a run replays: flow's and memory's, in v1's order.
fn ops(repo: &Repo) -> Vec<V1Op> {
    V1Workspace::open(&repo.v1.nxs())
        .unwrap()
        .ops()
        .unwrap()
        .into_iter()
        .filter(|op| op.domain == "task" || op.domain == "fact")
        .collect()
}

fn has(found: &[Mismatch], kind: &str, item: &str, field: &str) -> bool {
    found
        .iter()
        .any(|m| m.kind == kind && m.item == item && m.field == field)
}

#[test]
fn a_complete_run_verifies_without_a_mismatch() {
    let repo = Repo::new("verify-clean", &log());
    let moved = repo.migrate().unwrap();
    let found = block_on(verify::verify(&repo.device(), &moved.run, &ops(&repo))).unwrap();
    assert_eq!(found, Vec::<Mismatch>::new());
}

#[test]
fn a_note_and_a_record_that_differ_from_v1s_log_are_mismatches() {
    let repo = Repo::new("verify-note", &log());
    let moved = repo.migrate().unwrap();
    let mut ops = ops(&repo);
    let note = ops
        .iter_mut()
        .find(|op| op.op_type == "note_add")
        .expect("the log holds a note");
    note.value = Some("Seen on Windows.".to_owned());
    let note = note.op_id.clone();

    let found = block_on(verify::verify(&repo.device(), &moved.run, &ops)).unwrap();
    let expected_note = Mismatch {
        kind: KIND_NOTE.to_owned(),
        item: note.clone(),
        field: "body".to_owned(),
        v1: Some("Seen on Windows.".to_owned()),
        space: None,
    };
    let shown = Mismatch {
        kind: KIND_NOTE.to_owned(),
        item: "6j6v.aaaa".to_owned(),
        field: "body".to_owned(),
        v1: None,
        space: Some("Seen on Linux.".to_owned()),
    };
    assert!(found.contains(&expected_note), "{found:#?}");
    assert!(found.contains(&shown), "{found:#?}");
    assert!(has(&found, KIND_RECORD, &note, "payload"), "{found:#?}");
    let mut sorted = found.clone();
    sorted.sort();
    assert_eq!(found, sorted, "the mismatches are ordered");
}

#[test]
fn a_second_record_of_an_op_and_a_signature_that_fails_are_mismatches() {
    let repo = Repo::new("verify-record", &log());
    let moved = repo.migrate().unwrap();
    let ops = ops(&repo);
    let device = repo.device();
    let first = &ops[0];
    let held = block_on(replay::records(&device, &moved.run))
        .unwrap()
        .into_iter()
        .find(|r| r.origin == first.op_id)
        .unwrap();
    let forged = Replayed {
        record: Record {
            run: moved.run.clone(),
            origin: first.op_id.clone(),
            position: 99,
            kind: held.kind.clone(),
            item: held.item.clone(),
            author: first.author.clone(),
            wall_clock: first.wall_clock.clone(),
            lamport: first.lamport,
            site: first.site,
            key_id: first.key_id.clone(),
            sig: Some("A".repeat(86)),
            provenance: "own".to_owned(),
            payload: held.payload.clone(),
            outcome: Outcome::Applied,
        },
        ticket: None,
        changes: Vec::new(),
        notes: Vec::new(),
    };
    block_on(replay::write(&device, &mut MovedTickets::default(), forged)).unwrap();

    let found = block_on(verify::verify(&device, &moved.run, &ops)).unwrap();
    let count = Mismatch {
        kind: KIND_RECORD.to_owned(),
        item: first.op_id.clone(),
        field: "records".to_owned(),
        v1: Some("1".to_owned()),
        space: Some("2".to_owned()),
    };
    assert!(found.contains(&count), "{found:#?}");
    assert!(has(&found, KIND_RECORD, &first.op_id, "sig"), "{found:#?}");
}
