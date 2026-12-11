//! NXS-381: a database of a run that is paused takes no more of the run's changes, so once a
//! dropped run has paused its databases, no sync thread of theirs writes into the device's
//! database after the drop.
//!
//! NXS-389: a run begun, or carried on, returns only once the device holds the run as its member
//! wrote it, so a run that stops at any point after it returns is one the device holds on disk,
//! and the next run carries it on.
//!
//! NXS-425: a run ends only once the device holds the run's state as its member wrote it, not
//! only the run's records: the device can hear of the records before it hears of the change that
//! ends the run.

use std::thread;
use std::time::{Duration, Instant};

use super::{begin, carry_on, pause, received, settle, written, Begin, CarryOn, RunError, WAIT};
use crate::members::tests::{block_on, data_dir, keys, scratch};
use crate::migration::replay;
use crate::opened::{self, Opened};
use crate::space::init;
use crate::sync::POLL;
use nocentraldb::Value;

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

fn begin_run(name: &str) -> Begin {
    Begin {
        name: name.to_owned(),
        workspace: WORKSPACE.to_owned(),
        replica: "uuid-1 ab".to_owned(),
        started_at: "2026-12-08T00:00:00Z".to_owned(),
        ops: 0,
    }
}

#[test]
fn a_run_begins_only_once_the_device_holds_it() {
    let base = scratch("migration-run-held");
    let data = data_dir(&base.join("data"));
    let repo = base.join("repo");
    block_on(init(&repo, &data, keys(&data))).unwrap();

    let run = block_on(begin(&repo, &data, keys(&data), begin_run("run-1"))).unwrap();

    let id = run.run().to_owned();
    assert_eq!(
        state(&run.device, &id).as_deref(),
        Some("replaying"),
        "the device holds the run when begin returns"
    );
    drop(run);
    let device = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
    assert_eq!(
        state(&device, &id).as_deref(),
        Some("replaying"),
        "the device's database on disk holds the run once the run is gone"
    );
}

#[test]
fn a_run_carried_on_returns_only_once_the_device_holds_its_new_member() {
    let base = scratch("migration-run-carried-held");
    let data = data_dir(&base.join("data"));
    let repo = base.join("repo");
    block_on(init(&repo, &data, keys(&data))).unwrap();
    let first = block_on(begin(&repo, &data, keys(&data), begin_run("run-1"))).unwrap();
    let id = first.run().to_owned();
    let stopped = first.member().member.clone();
    drop(first);

    let carried = block_on(carry_on(
        &repo,
        &data,
        keys(&data),
        CarryOn {
            name: "run-2".to_owned(),
            run: id.clone(),
            stopped,
            workspace: WORKSPACE.to_owned(),
        },
    ))
    .unwrap();

    let member = carried.member().member.clone();
    let held = block_on(replay::runs(&carried.device, WORKSPACE))
        .unwrap()
        .into_iter()
        .find(|r| r.id == id)
        .map(|r| r.member);
    assert_eq!(held, Some(member), "the device holds the run's new member");
}

#[test]
fn the_device_holds_the_run_only_once_it_holds_the_runs_state() {
    let base = scratch("migration-run-state-held");
    let data = data_dir(&base.join("data"));
    let repo = base.join("repo");
    block_on(init(&repo, &data, keys(&data))).unwrap();
    let mut run = block_on(begin(&repo, &data, keys(&data), begin_run("run-1"))).unwrap();
    let id = run.run().to_owned();

    // The member ends the run while the relay has not heard of it: the device holds every record
    // of the run, has folded all the relay holds, and still holds the run as replaying.
    pause(&run.writer);
    block_on(replay::set_state(run.writer(), &id, "complete")).unwrap();
    let written = block_on(written(run.writer(), &id)).unwrap();
    let waited = block_on(received(&mut run.device, &id, &written, WATCH));
    assert!(
        matches!(waited, Err(RunError::TimedOut(_))),
        "the device does not hold the run before it holds its state: {waited:?}"
    );
    assert_eq!(state(&run.device, &id).as_deref(), Some("replaying"));

    block_on(run.writer.db().sync().resume());
    block_on(settle(&mut run.writer)).unwrap();
    block_on(received(&mut run.device, &id, &written, WAIT)).unwrap();
    assert_eq!(
        state(&run.device, &id).as_deref(),
        Some("complete"),
        "the device holds the run once it holds the state the member wrote"
    );
}

/// NXS-438: the device's database takes a write right after a run that synced is dropped. The
/// write comes as `nxs migrate` makes it, in the same process, when the run is gone. Since
/// NoCentralDB 0.5 a dropped database is closed before the drop returns (NOC-889), so no sync
/// thread of the run's databases still holds the file.
#[test]
fn the_device_takes_a_write_right_after_a_syncing_run_is_dropped() {
    let base = scratch("migration-run-dropped");
    let data = data_dir(&base.join("data"));
    let repo = base.join("repo");
    let space = block_on(init(&repo, &data, keys(&data))).unwrap().space;
    let space = space.parse().unwrap();

    for n in 0..ROUNDS {
        let run = block_on(begin(
            &repo,
            &data,
            keys(&data),
            begin_run(&format!("run-{n}")),
        ));
        let run = run.unwrap();
        let id = run.run().to_owned();
        block_on(replay::set_state(run.writer(), &id, "verifying")).unwrap();
        drop(run);

        let device = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
        let written = block_on(device.write(&space, |w| {
            w.create(
                "ticketsTicket",
                [
                    ("key", Value::from(format!("after.{n}"))),
                    ("type", Value::from("chore")),
                ],
            )
            .map(drop)
        }));
        assert!(
            written.is_ok(),
            "round {n}: the write after the drop failed: {written:?}"
        );
    }
}

/// How many runs [`the_device_takes_a_write_right_after_a_syncing_run_is_dropped`] drops: a late
/// write of a sync thread lands in a few milliseconds, so one round may miss it.
const ROUNDS: usize = 10;
