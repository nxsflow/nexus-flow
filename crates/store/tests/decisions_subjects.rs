//! RFC 0003, "decisionsSubject": `label` is always written, and `ticket` when the label is the key
//! of a ticket of the decision's own space, found through `ticketsTicket.byKey`. A resolved
//! subject prints the ticket's object id with the status `ok`, both when `decisions::add` returns
//! it and when `decisions::show` reads it back. A label that names no ticket of the space, a key
//! two tickets hold, and a ticket id of another tracker such as `NEX-22` stay label only, with
//! `object` and `status` `null`; `--ticket` still finds each through `byLabel`.

mod common;

use std::path::PathBuf;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::decisions::{self, Decision, DecisionKey, NewDecision, Subject};
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::init;
use nocentraldb::{ObjectId, Value};

/// A repository space, freshly made, open on the device's database.
fn repository(test: &str) -> (PathBuf, Opened, SpaceId) {
    let base = scratch(test);
    let data = data_dir(&base.join("data"));
    let report = block_on(init(&base.join("repo"), &data, keys(&data))).unwrap();
    let opened = block_on(opened::repository(&base.join("repo"), &data, keys(&data))).unwrap();
    (base, opened, report.space.parse().unwrap())
}

/// Writes a ticket with the key `key` into `space`; returns its object id.
fn ticket(opened: &Opened, space: &SpaceId, key: &str) -> ObjectId {
    let mut id = None;
    block_on(opened.write(space, |w| {
        id = Some(w.create(
            "ticketsTicket",
            [("key", Value::from(key)), ("type", Value::from("feature"))],
        )?);
        Ok(())
    }))
    .unwrap();
    id.unwrap()
}

/// A decision about `tickets`, decided by the owner, on 2026-12-01.
fn about(tickets: &[&str]) -> NewDecision {
    NewDecision {
        title: "A rule about some tickets".to_owned(),
        why: "Because it holds".to_owned(),
        instead_of: "The option not taken".to_owned(),
        topics: vec!["decisions".to_owned()],
        tickets: tickets.iter().map(|t| (*t).to_owned()).collect(),
        date: Some("2026-12-01".to_owned()),
        decided_by: Some("Carsten".to_owned()),
        ..NewDecision::default()
    }
}

fn subject(label: &str, object: Option<ObjectId>) -> Subject {
    Subject {
        label: label.to_owned(),
        kind: decisions::SubjectKind::Ticket,
        space: None,
        object: object.map(|id| id.to_string()),
        status: object.map(|_| "ok".to_owned()),
    }
}

/// The decision `added` as `show` reads it back by its object id.
fn shown(opened: &Opened, added: &Decision) -> Decision {
    block_on(decisions::show(opened, &DecisionKey::Id(added.id.clone()))).unwrap()
}

/// The `ticket` links of the subjects stored for `label`.
fn stored_tickets(opened: &Opened, space: &SpaceId, label: &str) -> Vec<Option<ObjectId>> {
    block_on(opened.find(
        space,
        "decisionsSubject",
        "byLabel",
        vec![Value::from(label)],
    ))
    .unwrap()
    .iter()
    .map(|s| s.get::<ObjectId>("ticket").unwrap())
    .collect()
}

#[test]
fn a_key_of_a_ticket_in_the_space_is_written_with_its_ticket() {
    let (base, opened, space) = repository("decision-subject-resolves");
    let id = ticket(&opened, &space, "ka.42");

    let added = block_on(decisions::add(&opened, about(&["ka.42"]))).unwrap();

    assert_eq!(added.handle, "2026-12-01-ka.42-a-rule-about-some-tickets");
    assert_eq!(added.subjects, [subject("ka.42", Some(id))]);
    assert_eq!(stored_tickets(&opened, &space, "ka.42"), [Some(id)]);
    let tickets = block_on(opened.find(
        &space,
        "decisionsSubject",
        "byTicket",
        vec![Value::from(id)],
    ))
    .unwrap();
    assert_eq!(tickets.len(), 1, "byTicket finds the subject");
    assert_eq!(shown(&opened, &added).subjects, added.subjects);
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn each_key_of_a_range_resolves_on_its_own() {
    let (base, opened, space) = repository("decision-subject-range");
    let first = ticket(&opened, &space, "ka.13");
    let last = ticket(&opened, &space, "ka.15");

    let added = block_on(decisions::add(&opened, about(&["ka.13..ka.15"]))).unwrap();

    assert_eq!(added.tickets, "ka.13..ka.15");
    assert_eq!(
        added.subjects,
        [
            subject("ka.13", Some(first)),
            subject("ka.14", None),
            subject("ka.15", Some(last)),
        ]
    );
    assert_eq!(shown(&opened, &added).subjects, added.subjects);
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_label_that_names_no_one_ticket_of_the_space_stays_label_only() {
    let (base, opened, space) = repository("decision-subject-unresolved");
    ticket(&opened, &space, "kb.7");
    ticket(&opened, &space, "kb.7");

    let added = block_on(decisions::add(&opened, about(&["ka.42", "kb.7", "NEX-22"]))).unwrap();

    assert_eq!(
        added.subjects,
        [
            subject("ka.42", None),
            subject("kb.7", None),
            subject("NEX-22", None),
        ]
    );
    for label in ["ka.42", "kb.7", "NEX-22"] {
        assert_eq!(stored_tickets(&opened, &space, label), [None], "{label}");
    }
    assert_eq!(shown(&opened, &added).subjects, added.subjects);
    std::fs::remove_dir_all(&base).unwrap();
}
