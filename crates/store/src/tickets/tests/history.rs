//! Reading a ticket's history as `nxs ticket history` prints it (RFC 0002, "Commands, JSON and
//! the seam"; RFC 0008, "The migration records"): a moved ticket's v1 part is its migration
//! records through `byTicket`, oldest first, each with its v1 author, time and change; a ticket
//! made in v2 has no v1 part, and the v2 part of every history waits for R6.

use super::create::{create, new};
use crate::members::tests::{block_on, Repo};
use crate::migration::replay::{
    self, start_run, Field, MovedTickets, Outcome, Record, Replayed, RunStart, TicketChange,
};
use crate::opened::Opened;
use crate::tickets::history::value::payload;
use crate::tickets::{self, History, V1Change, V1Value, WAITS_FOR};

/// Starts a run of the move and returns its object id.
fn run(opened: &Opened) -> String {
    block_on(start_run(
        opened,
        RunStart {
            workspace: "stream-1".to_owned(),
            replica: "uuid-1 ab".to_owned(),
            member: "m".repeat(64),
            started_at: "2026-12-01T00:00:00Z".to_owned(),
            ops: 4,
        },
    ))
    .unwrap()
}

/// The record of the op `origin` at `position`, on the v1 item `item`.
fn record(run: &str, origin: &str, position: i64, item: &str, kind: &str) -> Record {
    Record {
        run: run.to_owned(),
        origin: origin.to_owned(),
        position,
        kind: kind.to_owned(),
        item: item.to_owned(),
        author: Some(format!("author-{position}")),
        wall_clock: Some(format!("2025-03-0{}T05:06:07Z", position + 1)),
        lamport: position + 10,
        site: 2,
        key_id: None,
        sig: None,
        provenance: "unsigned".to_owned(),
        payload: Some("cGF5bG9hZA".to_owned()),
        outcome: Outcome::Applied,
    }
}

/// The op that creates the ticket of the v1 item `v1_id`.
fn created(record: Record, v1_id: &str) -> Replayed {
    let change = TicketChange {
        create: true,
        set: vec![
            ("type", Field::Text("bug".to_owned())),
            ("title", Field::Text(format!("Item {v1_id}"))),
        ],
        ..TicketChange::new(v1_id, "ana", "2025-03-01T05:06:07Z")
    };
    Replayed {
        record,
        ticket: Some(v1_id.to_owned()),
        changes: vec![change],
        notes: Vec::new(),
    }
}

/// The op that sets the title of the ticket of `v1_id`.
fn retitled(record: Record, v1_id: &str) -> Replayed {
    let change = TicketChange {
        set: vec![("title", Field::Text("Retitled".to_owned()))],
        ..TicketChange::new(v1_id, "ben", "2025-03-03T05:06:07Z")
    };
    Replayed {
        record,
        ticket: Some(v1_id.to_owned()),
        changes: vec![change],
        notes: Vec::new(),
    }
}

fn change(record: &Record) -> V1Change {
    V1Change {
        position: record.position,
        origin: record.origin.clone(),
        kind: record.kind.clone(),
        author: record.author.clone(),
        wall_clock: record.wall_clock.clone(),
        lamport: record.lamport,
        site: record.site,
        outcome: "applied".to_owned(),
        value: None,
    }
}

#[test]
fn a_moved_tickets_history_lists_every_op_record_in_v1_order() {
    let repo = Repo::new("ticket-history-moved");
    let opened = repo.opened();
    let run = run(&opened);
    let mut moved = MovedTickets::default();
    let ops = [
        created(record(&run, "op-a", 0, "ab.1", "task/item/create/"), "ab.1"),
        created(record(&run, "op-b", 1, "ab.2", "task/item/create/"), "ab.2"),
        retitled(
            Record {
                payload: Some(payload("item", "title", "set", Some("Retitled"))),
                ..record(&run, "op-c", 2, "ab.1", "task/item/set/title")
            },
            "ab.1",
        ),
        Replayed {
            record: Record {
                outcome: Outcome::NoEffect,
                payload: Some(payload("item", "title", "set", Some("Retitled"))),
                ..record(&run, "op-d", 3, "ab.1", "task/item/set/title")
            },
            ticket: Some("ab.1".to_owned()),
            changes: Vec::new(),
            notes: Vec::new(),
        },
    ];
    let records: Vec<Record> = ops.iter().map(|op| op.record.clone()).collect();
    for op in ops {
        block_on(replay::write(&opened, &mut moved, op)).unwrap();
    }
    let key = block_on(replay::moved(&opened, &moved)).unwrap()["ab.1"]
        .key
        .clone();

    let history = block_on(tickets::history(&opened, &key)).unwrap();

    let shown = block_on(tickets::show(&opened, &key)).unwrap();
    assert_eq!(
        history,
        History {
            key: shown.key,
            id: shown.id,
            v1_id: Some("ab.1".to_owned()),
            v1: Some(vec![
                change(&records[0]),
                V1Change {
                    value: Some(V1Value::Text("Retitled".to_owned())),
                    ..change(&records[2])
                },
                V1Change {
                    outcome: "noEffect".to_owned(),
                    value: Some(V1Value::Text("Retitled".to_owned())),
                    ..change(&records[3])
                },
            ]),
            waits_for: WAITS_FOR,
        }
    );
}

#[test]
fn a_ticket_made_in_v2_reports_that_its_history_waits_for_r6() {
    let repo = Repo::new("ticket-history-v2");
    let opened = repo.opened();
    let ticket = create(&opened, new("chore", "Made in v2"));

    let history = block_on(tickets::history(&opened, &ticket.key)).unwrap();

    assert_eq!(
        history,
        History {
            key: ticket.key,
            id: ticket.id,
            v1_id: None,
            v1: None,
            waits_for: WAITS_FOR,
        }
    );
    assert_eq!(WAITS_FOR, "R6");
}
