//! The move's write of a memory's decision (RFC 0008, "Memories"): one change writes the decision
//! with `tickets` `no ticket`, its topics, and one subject per reference, linked to the moved
//! ticket and named by its key, or named by the v1 id of an item that did not move. A decision
//! RFC 0003 would not take is refused, and nothing of it is written.

use nocentraldb::{Object, Value};

use super::{write, MemoryDecision, MemoryDecisionError};
use crate::members::tests::{block_on, Repo};
use crate::migration::replay::{
    self, Field, MovedTickets, Outcome, Record, Replayed, RunStart, TicketChange,
};
use crate::opened::Opened;

const AT: &str = "2025-03-04T05:06:07Z";

fn find(opened: &Opened, collection: &str, index: &str, equal: Vec<Value>) -> Vec<Object> {
    let (space, _) = &opened.spaces()[0];
    block_on(opened.find(space, collection, index, equal)).unwrap()
}

fn text(object: &Object, field: &str) -> Option<String> {
    object.get::<&str>(field).unwrap().map(str::to_owned)
}

/// A run that moved the v1 item `ab.moved`, and the tickets it wrote.
fn moved(opened: &Opened) -> MovedTickets {
    let run = block_on(replay::start_run(
        opened,
        RunStart {
            workspace: "stream-1".to_owned(),
            replica: "uuid-1 ab".to_owned(),
            member: "m".repeat(64),
            started_at: "2026-12-01T00:00:00Z".to_owned(),
            ops: 1,
        },
    ))
    .unwrap();
    let mut tickets = MovedTickets::default();
    let change = TicketChange {
        create: true,
        set: vec![("title", Field::Text("Crash".to_owned()))],
        ..TicketChange::new("ab.moved", "ana", AT)
    };
    let record = Record {
        run,
        origin: "op-1".to_owned(),
        position: 0,
        kind: "task/item/create/".to_owned(),
        item: "ab.moved".to_owned(),
        author: Some("ana".to_owned()),
        wall_clock: Some(AT.to_owned()),
        lamport: 1,
        site: 1,
        key_id: None,
        sig: None,
        provenance: "unsigned".to_owned(),
        payload: None,
        outcome: Outcome::Applied,
    };
    let replayed = Replayed {
        record,
        ticket: Some("ab.moved".to_owned()),
        changes: vec![change],
        notes: Vec::new(),
    };
    block_on(replay::write(opened, &mut tickets, replayed)).unwrap();
    tickets
}

fn decision() -> MemoryDecision {
    MemoryDecision {
        handle: "2025-03-04-no-ticket-auth".to_owned(),
        date: "2025-03-04".to_owned(),
        title: "Tokens expire after an hour.".to_owned(),
        decided_by: "ana".to_owned(),
        why: "carried over from memory".to_owned(),
        instead_of: "carried over from memory".to_owned(),
        body: "Tokens expire after an hour.".to_owned(),
        topics: vec!["auth".to_owned(), "arch".to_owned()],
        refs: vec!["ab.gone".to_owned(), "ab.moved".to_owned()],
    }
}

#[test]
fn a_reference_is_a_subject_linked_to_the_moved_ticket_or_named_by_its_v1_id() {
    let repo = Repo::new("memory-decision-subjects");
    let opened = repo.opened();
    let tickets = moved(&opened);
    let id = block_on(write(&opened, &tickets, &decision())).unwrap();

    let decision = &find(
        &opened,
        "decisionsDecision",
        "byHandle",
        vec![Value::from("2025-03-04-no-ticket-auth")],
    )[0];
    assert_eq!(decision.id().to_string(), id);
    assert_eq!(text(decision, "tickets").as_deref(), Some("no ticket"));
    let ticket = &find(
        &opened,
        "ticketsTicket",
        "byV1Id",
        vec![Value::from("ab.moved")],
    )[0];
    let key = text(ticket, "key").unwrap();
    let gone = find(
        &opened,
        "decisionsSubject",
        "byLabel",
        vec![Value::from("ab.gone")],
    );
    assert_eq!(gone.len(), 1);
    assert_eq!(
        gone[0].get::<nocentraldb::ObjectId>("ticket").unwrap(),
        None
    );
    let linked = find(
        &opened,
        "decisionsSubject",
        "byLabel",
        vec![Value::from(key.as_str())],
    );
    assert_eq!(
        linked.len(),
        1,
        "the moved item is named by its ticket's key {key}"
    );
    assert_eq!(
        linked[0].get::<nocentraldb::ObjectId>("ticket").unwrap(),
        Some(ticket.id())
    );
    let topics: Vec<String> = ["auth", "arch"]
        .iter()
        .flat_map(|t| find(&opened, "decisionsTopic", "byTopic", vec![Value::from(*t)]))
        .map(|t| text(&t, "topic").unwrap())
        .collect();
    assert_eq!(topics, ["auth", "arch"]);
}

#[test]
fn a_decision_rfc_0003_would_not_take_is_refused_and_nothing_is_written() {
    let repo = Repo::new("memory-decision-refused");
    let opened = repo.opened();
    let tickets = moved(&opened);
    let refused = [
        MemoryDecision {
            title: "x".repeat(201),
            ..decision()
        },
        MemoryDecision {
            title: "two\nlines".to_owned(),
            ..decision()
        },
        MemoryDecision {
            topics: vec!["Not A Tag".to_owned()],
            ..decision()
        },
        MemoryDecision {
            date: "2025-02-30".to_owned(),
            ..decision()
        },
    ];
    for decision in refused {
        let written = block_on(write(&opened, &tickets, &decision));
        assert!(
            matches!(written, Err(MemoryDecisionError::Invalid { .. })),
            "{decision:?}: {written:?}"
        );
    }
    assert!(find(&opened, "decisionsDecision", "byDate", vec![]).is_empty());
}
