//! NXS-381: a database of a run that is paused takes no more of the run's changes, so once a
//! dropped run has paused its databases, no sync thread of theirs writes into the device's
//! database after the drop.

use std::thread;
use std::time::{Duration, Instant};

use super::{begin, pause, settle, Begin};
use crate::members::tests::{block_on, data_dir, keys, scratch};
use crate::migration::replay;
use crate::opened::Opened;
use crate::space::init;
use crate::sync::POLL;

const WORKSPACE: &str = "stream-1";

/// How long the device is watched for a change it must not take: the run's relay is on loopback
/// in this process, so a change it takes arrives within a few polls.
const WATCH: Duration = Duration::from_secs(3);

/// The state the device holds for the run `run`.
fn state(device: &Opened, run: &str) -> Option<String> {
    block_on(replay::runs(device, WORKSPACE))
        .unwrap()
        .into_iter()
        .find(|r| r.id == run)
        .map(|r| r.state)
}

/// Whether the device holds `expected` as the run's state within [`WATCH`].
fn takes(device: &Opened, run: &str, expected: &str) -> bool {
    let deadline = Instant::now() + WATCH;
    loop {
        if state(device, run).as_deref() == Some(expected) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(POLL);
    }
}

#[test]
fn a_paused_device_takes_no_more_of_the_runs_changes() {
    let base = scratch("migration-run-paused");
    let data = data_dir(&base.join("data"));
    let repo = base.join("repo");
    block_on(init(&repo, &data, keys(&data))).unwrap();
    let begin_run = Begin {
        name: "run-1".to_owned(),
        workspace: WORKSPACE.to_owned(),
        replica: "uuid-1 ab".to_owned(),
        started_at: "2026-12-08T00:00:00Z".to_owned(),
        ops: 0,
    };
    let mut run = block_on(begin(&repo, &data, keys(&data), begin_run)).unwrap();
    let id = run.run().to_owned();

    block_on(replay::set_state(run.writer(), &id, "verifying")).unwrap();
    assert!(
        takes(&run.device, &id, "verifying"),
        "while it syncs, the device takes the member's change"
    );

    pause(&run.device);
    block_on(replay::set_state(run.writer(), &id, "complete")).unwrap();
    block_on(settle(&mut run.writer)).unwrap();
    assert!(
        !takes(&run.device, &id, "complete"),
        "once paused, the device takes no more of the run's changes, though the relay holds them"
    );
    assert_eq!(state(&run.device, &id).as_deref(), Some("verifying"));
}
