//! NXS-301: a run of the move writes through the migration member, which syncs the repository
//! space through a relay of the run's own on loopback (RFC 0008, "The migration member", "The
//! run's own relay"). The device and the member sync the space through it before the replay, the
//! device syncs the member's changes back before the member is removed, and the relay stops with
//! the run. The device's usual relay is never reached.
//!
//! NoCentralDB does not yet read who signed a change (R6), so a change signed by the migration
//! member shows here by what only that member's database writes: keys minted with its tag, in a
//! space the device holds only through the run's relay.

mod common;

use std::net::TcpStream;
use std::path::{Path, PathBuf};

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::device::{DeviceSettings, RelayUrl};
use nexus_flow_store::members::{self, MemberKind};
use nexus_flow_store::migration::replay::{
    self, Field, MovedTickets, Outcome, Record, Replayed, TicketChange,
};
use nexus_flow_store::migration::run::{self, Begin};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::init;
use nexus_flow_store::sync;

const AT: &str = "2025-03-04T05:06:07Z";

/// A repository with its space, created by the device, and its data directory.
fn repository(test: &str) -> (PathBuf, DataDir) {
    let base = scratch(test);
    let data = data_dir(&base.join("data"));
    block_on(init(&base.join("repo"), &data, keys(&data))).unwrap();
    (base.join("repo"), data)
}

fn device(repo: &Path, data: &DataDir) -> Opened {
    block_on(opened::repository(repo, data, keys(data))).unwrap()
}

fn begin(name: &str) -> Begin {
    Begin {
        name: name.to_owned(),
        workspace: "stream-1".to_owned(),
        replica: "uuid-1 ab".to_owned(),
        started_at: "2026-12-02T00:00:00Z".to_owned(),
        ops: 2,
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

#[test]
fn the_moves_changes_are_the_migration_members_and_the_device_holds_them_after_the_run() {
    let (repo, data) = repository("migration-run-signed");
    let device_tag = block_on(members::list(&device(&repo, &data)))
        .unwrap()
        .into_iter()
        .find(|m| m.kind == MemberKind::Device)
        .and_then(|m| m.tag)
        .unwrap();

    let started = block_on(run::begin(&repo, &data, keys(&data), begin("run-1"))).unwrap();
    let id = started.run().to_owned();
    let member = started.member().clone();
    let mut moved = MovedTickets::default();
    for (position, v1_id) in ["6j6v.pzkb", "6j6v.qqqq"].into_iter().enumerate() {
        let replayed = created(&id, position as i64, v1_id);
        block_on(replay::write(started.writer(), &mut moved, replayed)).unwrap();
    }
    block_on(started.end()).unwrap();

    let device = device(&repo, &data);
    let records = block_on(replay::records(&device, &id)).unwrap();
    assert_eq!(
        records
            .iter()
            .map(|r| r.origin.as_str())
            .collect::<Vec<_>>(),
        ["op-0", "op-1"],
        "the device holds every record of the run"
    );
    let tickets = block_on(replay::moved(&device, &moved)).unwrap();
    let keys: Vec<&str> = tickets.values().map(|t| t.key.as_str()).collect();
    assert_eq!(keys.len(), 2, "{keys:?}");
    assert_ne!(member.tag, device_tag);
    for key in keys {
        assert!(
            key.starts_with(&format!("{}.", member.tag)),
            "{key} is minted with the migration member's tag {}",
            member.tag
        );
    }
    assert!(
        block_on(members::list(&device))
            .unwrap()
            .iter()
            .all(|m| m.member != member.member),
        "the migration member is removed at the end of the run"
    );
}

#[test]
fn the_runs_relay_stops_with_the_run_and_keeps_nothing() {
    let (repo, data) = repository("migration-run-relay-stops");

    let started = block_on(run::begin(&repo, &data, keys(&data), begin("run-1"))).unwrap();
    let address = started
        .relay()
        .strip_prefix("ws://")
        .expect("a ws:// URL")
        .to_owned();
    assert!(
        address.starts_with("127.0.0.1:"),
        "{address} is on loopback"
    );
    assert!(
        TcpStream::connect(&address).is_ok(),
        "it runs during the run"
    );
    block_on(started.end()).unwrap();

    assert!(
        TcpStream::connect(&address).is_err(),
        "the relay at {address} stopped with the run"
    );
    assert!(
        !data.migration("run-1").unwrap().exists(),
        "the run leaves no folder behind"
    );
}

#[test]
fn the_move_never_reaches_the_devices_usual_relay() {
    let (repo, data) = repository("migration-run-offline");
    // Nothing listens on the discard port of the loopback: the device's usual relay is down.
    let usual: RelayUrl = "ws://127.0.0.1:9".parse().unwrap();
    sync::set_relay(&data, &usual).unwrap();

    let started = block_on(run::begin(&repo, &data, keys(&data), begin("run-1"))).unwrap();
    let id = started.run().to_owned();
    let mut moved = MovedTickets::default();
    block_on(replay::write(
        started.writer(),
        &mut moved,
        created(&id, 0, "6j6v.pzkb"),
    ))
    .unwrap();
    block_on(started.end()).unwrap();

    let settings = DeviceSettings::read(&data).unwrap();
    assert_eq!(settings.relay, Some(usual), "the usual relay is kept");
    assert_eq!(settings.synced_at, None, "no sync with it is recorded");
    let device = device(&repo, &data);
    assert_eq!(block_on(replay::records(&device, &id)).unwrap().len(), 1);
}
