//! NXS-389: one run of the move at a time on a data directory. A second run waits for the lock
//! the first holds, says once that it waits, and takes it when the first releases it. The lock is
//! released when its guard is dropped, though another descriptor of the same open file, as a
//! process forked during the run holds until it execs, is still open.

use std::fs::OpenOptions;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

use super::take;
use crate::members::tests::{data_dir, scratch};

/// How long a second take is watched for not returning while the first holds the lock.
const HELD: Duration = Duration::from_millis(500);

#[test]
fn a_second_run_waits_for_the_first_and_says_so_once() {
    let base = scratch("migration-lock-wait");
    let data = data_dir(&base.join("data"));
    let first = take(&data, || panic!("the first run does not wait")).unwrap();
    let said = Arc::new(AtomicUsize::new(0));
    let (sent, taken) = mpsc::channel();

    let second = {
        let data = data.clone();
        let said = said.clone();
        thread::spawn(move || {
            let lock = take(&data, || {
                said.fetch_add(1, Ordering::SeqCst);
            })
            .unwrap();
            sent.send(()).unwrap();
            lock
        })
    };

    assert!(
        taken.recv_timeout(HELD).is_err(),
        "the second run does not take the lock while the first holds it"
    );
    assert_eq!(said.load(Ordering::SeqCst), 1, "it says once that it waits");
    drop(first);
    taken
        .recv_timeout(Duration::from_secs(10))
        .expect("the second run takes the lock once the first releases it");
    drop(second.join().unwrap());
    assert_eq!(said.load(Ordering::SeqCst), 1);
}

#[test]
fn dropping_the_guard_releases_the_lock_while_a_copy_of_its_file_is_open() {
    let base = scratch("migration-lock-release");
    let data = data_dir(&base.join("data"));
    let lock = take(&data, || panic!("nothing holds the lock yet")).unwrap();
    // A descriptor of the same open file description, as a child forked during the run holds
    // until it execs: an flock lives as long as the last one.
    let copy = lock.file().try_clone().unwrap();
    let child = std::process::Command::new("sleep")
        .arg("5")
        .spawn()
        .unwrap();

    drop(lock);

    let other = OpenOptions::new()
        .write(true)
        .open(data.root().join("migration/.lock"))
        .unwrap();
    assert!(
        other.try_lock().is_ok(),
        "the lock is released though a copy of its file is still open"
    );
    drop(copy);
    let mut child = child;
    let _ = child.kill();
    let _ = child.wait();
}
