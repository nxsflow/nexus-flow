//! NXS-186: a run of the move, from the v1 workspace on disk to a verified space (RFC 0008, "A
//! second run, and a run that stopped", "Verifying"). A second run looks up the workspace's runs
//! through `byWorkspace` and the replica's ops through `byOrigin`: it starts a run, carries on one
//! that stopped, finds one complete, or refuses one whose verification failed. A run stopped after
//! any change and carried on gives the space an uninterrupted run gives, and a difference between
//! v1 and the space sets `verificationFailed` with the v1 value and the space's.

mod fixture;
mod moved_repo;
mod replay_run;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use moved_repo::{log, Repo, WORKSPACE};
use nexus_flow_migrate::marker;
use nexus_flow_migrate::run::{self, MigrateError, Mismatch, Started, State};
use nexus_flow_migrate::verify::{FIELD_TITLE, KIND_TICKET};
use nexus_flow_store::decisions::{self, DecisionFilter};
use nexus_flow_store::migration::replay::{self, MovedTicket, StoredRecord};
use nexus_flow_store::opened::Opened;
use nexus_flow_store::tickets::{self, TicketUpdate};
use replay_run::block_on;

/// What the space holds after a run, with each key's tag left out: two spaces mint with tags of
/// their own.
#[derive(Debug, PartialEq, Eq)]
struct Space {
    tickets: BTreeMap<String, MovedTicket>,
    notes: BTreeMap<String, Vec<(String, String, String)>>,
    records: Vec<StoredRecord>,
    decisions: Vec<(String, String, String)>,
    /// How many tags the keys were minted with.
    tags: usize,
}

fn space(device: &Opened, run: &str) -> Space {
    let resumed = block_on(replay::resume(device, run)).unwrap();
    let mut tickets = block_on(replay::moved(device, &resumed.tickets)).unwrap();
    let mut tags = Vec::new();
    for ticket in tickets.values_mut() {
        let (tag, number) = ticket.key.split_once('.').unwrap();
        if !tags.contains(&tag.to_owned()) {
            tags.push(tag.to_owned());
        }
        ticket.key = number.to_owned();
    }
    let notes = block_on(replay::notes_by_ticket(device, &resumed.tickets))
        .unwrap()
        .into_iter()
        .map(|(item, notes)| {
            let mut notes: Vec<_> = notes
                .into_iter()
                .map(|n| (n.body, n.created_at, n.created_by))
                .collect();
            // Notes of the same time come in the order of their object ids, which differ.
            notes.sort();
            (item, notes)
        })
        .collect();
    let mut decisions: Vec<(String, String, String)> =
        block_on(decisions::list_full(device, &DecisionFilter::default()))
            .unwrap()
            .into_iter()
            .map(|d| (d.handle, d.title, d.body))
            .collect();
    decisions.sort();
    Space {
        tickets,
        notes,
        records: block_on(replay::records(device, run)).unwrap(),
        decisions,
        tags: tags.len(),
    }
}

/// The key of the ticket the run `run` wrote for the v1 item `item`, once the device holds it.
///
/// The run writes as its migration member, and the device holds a change only once it synced it
/// through the run's own relay, which stops with the run. A run stopped before its end leaves the
/// rest to the next run, so a test that reads the device before that waits for what it reads
/// while the run is still open (NXS-546, NXS-594).
fn held_key(repo: &Repo, run: &str, item: &str) -> String {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let device = repo.device();
        let resumed = block_on(replay::resume(&device, run)).unwrap();
        if let Some(ticket) = block_on(replay::moved(&device, &resumed.tickets))
            .unwrap()
            .remove(item)
        {
            return ticket.key;
        }
        drop(device);
        assert!(
            Instant::now() < deadline,
            "the device holds no ticket for {item}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The state the space records for the run `run`.
fn stored_state(device: &Opened, run: &str) -> String {
    block_on(replay::runs(device, WORKSPACE))
        .unwrap()
        .into_iter()
        .find(|r| r.id == run)
        .unwrap()
        .state
}

#[test]
fn with_no_run_the_move_starts_one_marks_the_workspace_and_ends_complete_and_verified() {
    let repo = Repo::new("start", &log());
    let moved = repo.migrate().unwrap();
    assert_eq!(moved.state, State::Complete);
    assert_eq!(moved.mismatches, Vec::<Mismatch>::new());
    let device = repo.device();
    assert_eq!(stored_state(&device, &moved.run), "complete");
    let marker = marker::read(&repo.v1.nxs())
        .unwrap()
        .expect("the workspace is marked");
    assert_eq!(marker.run, moved.run);
    let moved_space = space(&device, &moved.run);
    assert_eq!(moved_space.tickets.len(), 2);
    assert_eq!(moved_space.decisions.len(), 3, "two memories and one file");
    assert_eq!(moved_space.tags, 1, "one migration member's tag");
}

#[test]
fn a_second_run_after_a_complete_one_is_already_complete_and_writes_nothing() {
    let repo = Repo::new("again", &log());
    let first = repo.migrate().unwrap();
    let before = space(&repo.device(), &first.run);
    let second = repo.migrate().unwrap();
    assert_eq!(second.state, State::AlreadyComplete);
    assert_eq!(second.run, first.run);
    let device = repo.device();
    assert_eq!(block_on(replay::runs(&device, WORKSPACE)).unwrap().len(), 1);
    assert_eq!(space(&device, &first.run), before);
}

#[test]
fn a_complete_run_writes_the_marker_where_the_replica_has_none() {
    let repo = Repo::new("remark", &log());
    let first = repo.migrate().unwrap();
    // A replica with no marker: its header is v1's, as on a second clone.
    marker::undo(&repo.v1.nxs()).unwrap();
    let second = repo.migrate().unwrap();
    assert_eq!(second.state, State::AlreadyComplete);
    assert_eq!(
        marker::read(&repo.v1.nxs()).unwrap().map(|m| m.run),
        Some(first.run)
    );
}

#[test]
fn a_run_killed_after_any_change_and_carried_on_gives_the_same_space() {
    let ops = log();
    let whole = Repo::new("whole", &ops);
    let uninterrupted = whole.migrate().unwrap();
    let expected = space(&whole.device(), &uninterrupted.run);
    let mut stop = 0;
    loop {
        let repo = Repo::new(&format!("killed-{stop}"), &ops);
        let Started::Moving(mut migration) =
            block_on(run::Migration::start(&repo.input())).unwrap()
        else {
            panic!("a first run starts");
        };
        let mut more = true;
        for _ in 0..stop {
            more = block_on(migration.step()).unwrap();
            if !more {
                break;
            }
        }
        let run = migration.run().to_owned();
        drop(migration);
        let carried = repo.migrate().unwrap();
        assert_eq!(
            carried.state,
            State::Complete,
            "stopped after {stop} changes"
        );
        assert_eq!(
            carried.run, run,
            "the stopped run is carried on, not a new one"
        );
        let device = repo.device();
        assert_eq!(
            space(&device, &run),
            expected,
            "stopped after {stop} changes"
        );
        assert_eq!(block_on(replay::runs(&device, WORKSPACE)).unwrap().len(), 1);
        if !more {
            break;
        }
        stop += 1;
    }
    assert!(stop > 8, "the run took {stop} changes");
}

#[test]
fn a_mismatch_sets_verification_failed_and_lists_the_v1_and_the_space_value() {
    let repo = Repo::new("mismatch", &log());
    let Started::Moving(mut migration) = block_on(run::Migration::start(&repo.input())).unwrap()
    else {
        panic!("a first run starts");
    };
    while block_on(migration.step()).unwrap() {}
    let run = migration.run().to_owned();
    let key = held_key(&repo, &run, "6j6v.bbbb");
    drop(migration);
    let device = repo.device();
    block_on(tickets::update(
        &device,
        &key,
        TicketUpdate {
            set: vec![("title".to_owned(), "Changed in v2".to_owned())],
            ..TicketUpdate::default()
        },
    ))
    .unwrap();
    drop(device);

    let refused = repo.migrate().unwrap_err();
    let expected = vec![Mismatch {
        kind: KIND_TICKET.to_owned(),
        item: "6j6v.bbbb".to_owned(),
        field: FIELD_TITLE.to_owned(),
        v1: Some("Dark mode".to_owned()),
        v2: Some("Changed in v2".to_owned()),
    }];
    match &refused {
        MigrateError::VerificationFailed {
            run: failed,
            mismatches,
        } => {
            assert_eq!(failed, &run);
            assert_eq!(mismatches, &expected);
        }
        other => panic!("refused with {other}"),
    }
    assert_eq!(refused.code(), Some("verification_failed"));
    assert_eq!(stored_state(&repo.device(), &run), "verificationFailed");

    // The space changes back since: a second run still refuses with the mismatches the run
    // stored, not with what the space holds now.
    let device = repo.device();
    block_on(tickets::update(
        &device,
        &key,
        TicketUpdate {
            set: vec![("title".to_owned(), "Dark mode".to_owned())],
            ..TicketUpdate::default()
        },
    ))
    .unwrap();
    drop(device);
    match repo.migrate().unwrap_err() {
        MigrateError::VerificationFailed { mismatches, .. } => {
            assert_eq!(
                mismatches, expected,
                "a second run refuses with the mismatches the run stored"
            )
        }
        other => panic!("refused with {other}"),
    }
}

#[test]
fn an_undone_run_is_followed_by_a_new_run() {
    let repo = Repo::new("undone", &log());
    let first = repo.migrate().unwrap();
    block_on(replay::end_run(
        &repo.device(),
        &first.run,
        "undone",
        "2026-12-08T11:00:00Z",
        None,
    ))
    .unwrap();
    marker::undo(&repo.v1.nxs()).unwrap();
    let second = repo.migrate().unwrap();
    assert_eq!(second.state, State::Complete);
    assert_ne!(second.run, first.run);
}
