//! NXS-389: one run of the move at a time on a device. A run takes the move's lock on the data
//! directory before it reads the runs for its plan and holds it until it ends; a second run waits,
//! and then finds the first run's state. Under the lock, a run discards the migration members of
//! runs that were killed before the device held them. An undo takes the lock too.

mod fixture;
mod moved_repo;
mod replay_run;

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use moved_repo::{log, Repo, WORKSPACE};
use nexus_flow_migrate::run::{self, Started, State};
use nexus_flow_store::members;
use nexus_flow_store::migration::{lock, member};
use replay_run::block_on;

/// How long a run is watched for not finishing while another holds the lock.
const HELD: Duration = Duration::from_millis(800);

#[test]
fn a_member_of_a_run_killed_before_the_device_held_it_is_discarded_by_the_next_run() {
    let repo = Repo::new("lock-orphan", &log());
    let orphan = block_on(member::create(&repo.device(), "run-killed", WORKSPACE)).unwrap();

    let moved = repo.migrate().unwrap();

    assert_eq!(moved.state, State::Complete);
    let listed = block_on(members::list(&repo.device())).unwrap();
    assert!(
        listed.iter().all(|m| m.member != orphan.member),
        "the orphaned migration member left the space"
    );
    assert!(!repo.data.migration("run-killed").unwrap().exists());
}

#[test]
fn a_second_run_waits_for_the_first_and_then_finds_it_complete() {
    let repo = Repo::new("lock-second", &log());
    let Started::Moving(first) = block_on(run::Migration::start(&repo.input())).unwrap() else {
        panic!("a first run starts");
    };
    let (sent, done) = mpsc::channel();
    let input = repo.input();
    let second = thread::spawn(move || {
        let moved = block_on(run::migrate(&input));
        sent.send(()).unwrap();
        moved
    });

    assert!(
        done.recv_timeout(HELD).is_err(),
        "the second run waits while the first holds the lock"
    );
    let first = block_on(first.finish()).unwrap();
    let second = second.join().unwrap().unwrap();

    assert_eq!(first.state, State::Complete);
    assert_eq!(second.state, State::AlreadyComplete);
    assert_eq!(second.run, first.run);
}

#[test]
fn an_undo_waits_for_a_run_that_holds_the_lock() {
    let repo = Repo::new("lock-undo", &log());
    repo.migrate().unwrap();
    let held = lock::take(&repo.data, || panic!("nothing holds the lock yet")).unwrap();
    let (sent, done) = mpsc::channel();
    let input = repo.input();
    let undo = thread::spawn(move || {
        let undone = block_on(nexus_flow_migrate::undo::undo(&input, "ana"));
        sent.send(()).unwrap();
        undone
    });

    assert!(
        done.recv_timeout(HELD).is_err(),
        "the undo waits while a run holds the lock"
    );
    drop(held);
    assert!(undo.join().unwrap().is_ok());
}
