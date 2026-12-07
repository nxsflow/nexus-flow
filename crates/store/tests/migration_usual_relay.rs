//! NXS-305: the move's changes reach the space's usual relay on the device's next sync (RFC 0008,
//! "The run's own relay"). A run writes the move through its migration member over the run's own
//! relay on loopback, the device syncs the member's changes back, and the member is removed. The
//! device then syncs against its usual relay, here a second in-process relay, and a second device
//! of the same developer, which syncs only against that relay, reads every change the migration
//! member signed: the run, its records and the tickets minted with the member's tag.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::device_join;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::migration::replay::{
    self, Field, MovedTickets, Outcome, Record, Replayed, TicketChange,
};
use nexus_flow_store::migration::run::{self, Begin};
use nexus_flow_store::model;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::init;
use nexus_flow_store::sync::{self, SyncStatus};
use nocentraldb::{Db, ObjectId, OpenOptions};

const AT: &str = "2025-03-04T05:06:07Z";

/// How long a sync against the usual relay may take before the test fails.
const WAIT: Option<Duration> = Some(Duration::from_secs(30));

/// The v1 items the run moves.
const ITEMS: [&str; 3] = ["6j6v.pzkb", "6j6v.qqqq", "6j6v.rrrr"];

/// The account identity of the device in `data`, as a relay's allowlist names it.
fn identity(data: &DataDir) -> String {
    let options = OpenOptions::new(model::LOCK)
        .path(data.device())
        .key_file(data.root().join("device.keys"));
    let db = block_on(Db::open(options)).unwrap();
    db.account().identity().expect("the device has an account")
}

/// A repository whose space the developer's first device created, and a second device of the
/// same developer paired into their account, each with a data directory of its own.
struct TwoDevices {
    base: PathBuf,
    repo: PathBuf,
    first: DataDir,
    second: DataDir,
}

impl TwoDevices {
    fn new(test: &str) -> TwoDevices {
        let base = scratch(test);
        let repo = base.join("repo");
        let first = data_dir(&base.join("first"));
        let second = data_dir(&base.join("second"));
        block_on(init(&repo, &first, keys(&first))).unwrap();
        let requested = block_on(device_join::request(&repo, &second, keys(&second))).unwrap();
        let opened = block_on(opened::repository(&repo, &first, keys(&first))).unwrap();
        let paired = block_on(device_join::pair(&opened, &requested.invitation)).unwrap();
        drop(opened);
        block_on(device_join::complete(
            &repo,
            &second,
            keys(&second),
            &paired.answer,
        ))
        .unwrap();
        TwoDevices {
            base,
            repo,
            first,
            second,
        }
    }

    /// Sets `relay` as both devices' usual relay.
    fn relay(&self, relay: &TestRelay) {
        for data in [&self.first, &self.second] {
            sync::set_relay(data, &relay.url().parse().unwrap()).unwrap();
        }
    }

    fn sync(&self, data: &DataDir) -> SyncStatus {
        block_on(sync::sync(&self.repo, data, keys(data), WAIT))
            .unwrap_or_else(|e| panic!("sync failed: {e}"))
    }

    fn open(&self, data: &DataDir) -> Opened {
        block_on(opened::repository(&self.repo, data, keys(data))).unwrap()
    }

    fn cleanup(self) {
        fs::remove_dir_all(&self.base).unwrap();
    }
}

fn begin(name: &str) -> Begin {
    Begin {
        name: name.to_owned(),
        workspace: "stream-1".to_owned(),
        replica: "uuid-1 ab".to_owned(),
        started_at: "2026-12-03T00:00:00Z".to_owned(),
        ops: ITEMS.len() as i64,
    }
}

/// The op at `position` that creates the ticket of the v1 item `v1_id`.
fn created(run: &str, position: i64, v1_id: &str) -> Replayed {
    Replayed {
        record: Record {
            run: run.to_owned(),
            origin: format!("op-{position}"),
            position,
            kind: "task/item/create".to_owned(),
            item: v1_id.to_owned(),
            author: Some("ana".to_owned()),
            wall_clock: Some(AT.to_owned()),
            lamport: position + 1,
            site: 1,
            key_id: None,
            sig: None,
            provenance: "unsigned".to_owned(),
            payload: None,
            outcome: Outcome::Applied,
        },
        ticket: Some(v1_id.to_owned()),
        changes: vec![TicketChange {
            create: true,
            set: vec![
                ("type", Field::Text("bug".to_owned())),
                ("title", Field::Text(format!("Item {v1_id}"))),
            ],
            ..TicketChange::new(v1_id, "ana", AT)
        }],
        notes: Vec::new(),
    }
}

/// The repository space `nexus-flow.toml` in `repo` names.
fn space_of(repo: &Path) -> SpaceId {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with("repository")).unwrap();
    line.split('"').nth(1).unwrap().parse().unwrap()
}

/// The member the run's `migrationRun` names, read from the repository space `opened` holds.
fn run_member(opened: &Opened, repo: &Path, run: &str) -> Option<String> {
    let space = space_of(repo);
    let run: ObjectId = run.parse().unwrap();
    let object = block_on(opened.get(&space, "migrationRun", run)).unwrap()?;
    object.get::<&str>("member").unwrap().map(|m| m.to_owned())
}

/// What the migration member wrote, as `opened` holds it: the member its run names, the origins
/// of the run's records, and each moved ticket's key and title, by v1 id.
type Moved = (Option<String>, Vec<String>, Vec<(String, String, String)>);

fn moved(opened: &Opened, repo: &Path, run: &str, tickets: &MovedTickets) -> Moved {
    let records = block_on(replay::records(opened, run))
        .unwrap()
        .into_iter()
        .map(|r| r.origin)
        .collect();
    let tickets = block_on(replay::moved(opened, tickets))
        .unwrap()
        .into_iter()
        .map(|(v1, t)| {
            let title = match t.fields.get("title") {
                Some(Field::Text(title)) => title.clone(),
                other => panic!("{v1} has no title: {other:?}"),
            };
            (v1, t.key, title)
        })
        .collect();
    (run_member(opened, repo, run), records, tickets)
}

#[test]
fn the_moves_changes_reach_the_usual_relay_on_the_devices_next_sync_and_another_device_reads_them()
{
    let devices = TwoDevices::new("migration-usual-relay");
    let usual = TestRelay::start(Options::new().allow_identity(&identity(&devices.first))).unwrap();
    devices.relay(&usual);
    devices.sync(&devices.first);
    devices.sync(&devices.second);

    let started = block_on(run::begin(
        &devices.repo,
        &devices.first,
        keys(&devices.first),
        begin("run-1"),
    ))
    .unwrap();
    assert_ne!(
        started.relay(),
        usual.url(),
        "the run has a relay of its own"
    );
    let id = started.run().to_owned();
    let member = started.member().clone();
    let mut tickets = MovedTickets::default();
    for (position, v1_id) in ITEMS.into_iter().enumerate() {
        let replayed = created(&id, position as i64, v1_id);
        block_on(replay::write(started.writer(), &mut tickets, replayed)).unwrap();
    }
    block_on(started.end()).unwrap();

    let written = moved(&devices.open(&devices.first), &devices.repo, &id, &tickets);
    assert_eq!(written.0.as_deref(), Some(member.member.as_str()));
    assert_eq!(written.1, ["op-0", "op-1", "op-2"]);
    assert_eq!(written.2.len(), ITEMS.len(), "{:?}", written.2);
    for (v1, key, _) in &written.2 {
        assert!(
            key.starts_with(&format!("{}.", member.tag)),
            "{v1}'s key {key} is minted with the migration member's tag {}",
            member.tag
        );
    }
    let second = devices.open(&devices.second);
    assert_eq!(
        moved(&second, &devices.repo, &id, &tickets),
        (None, vec![], vec![]),
        "the second device holds nothing of the move before the first device syncs"
    );
    drop(second);

    let first = devices.sync(&devices.first);
    assert_eq!(first.unconfirmed, 0, "the usual relay confirmed the move");
    assert!(first.synced_at.is_some());
    let second = devices.sync(&devices.second);
    assert_eq!(second.unconfirmed, 0);

    assert_eq!(
        moved(&devices.open(&devices.second), &devices.repo, &id, &tickets),
        written,
        "the second device reads every change the migration member signed, from the usual relay"
    );
    devices.cleanup();
}
