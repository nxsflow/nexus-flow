//! References out of the space (RFC 0002, "References out of the space"): `reference` adds a
//! `cites` reference from a ticket to a ticket of another repository space, named as
//! `<space id>/<object id>` or by a key another space the member holds has, or removes it with
//! `remove`; `show` lists each reference with the state it has for the reader: `ok`,
//! `not_accessible` or `missing`.

use std::fs;
use std::path::PathBuf;

use nocentraldb::{Object, Value};

use super::create::{create, new};
use crate::members::tests::{block_on, keys, Repo};
use crate::opened::{self, Opened};
use crate::requests;
use crate::space::init;
use crate::tickets::keys::KeyError;
use crate::tickets::{self, NewReference, Reference, Ticket, TicketError};

/// The references' collection.
const REFERENCES: &str = "ticketsReference";

/// A second repository beside `repo`'s, whose space the same device holds.
struct Second {
    path: PathBuf,
    space: String,
}

impl Second {
    fn new(repo: &Repo) -> Second {
        let path = repo.base.join("second");
        fs::create_dir_all(&path).unwrap();
        let space = block_on(init(&path, &repo.data, keys(&repo.data)))
            .unwrap()
            .space;
        Second { path, space }
    }

    fn opened(&self, repo: &Repo) -> Opened {
        block_on(opened::repository(&self.path, &repo.data, keys(&repo.data))).unwrap()
    }
}

/// A `cites` reference to `target`.
fn cites(target: &str) -> NewReference {
    NewReference {
        kind: "cites".to_owned(),
        target: target.to_owned(),
        ..NewReference::default()
    }
}

fn refer(opened: &Opened, key: &str, new: NewReference) -> Result<Ticket, TicketError> {
    block_on(tickets::reference(opened, key, new))
}

/// The stored references of the ticket `id`.
fn stored(opened: &Opened, id: &str) -> Vec<Object> {
    let (space, _) = &opened.spaces()[0];
    let id: nocentraldb::ObjectId = id.parse().unwrap();
    block_on(opened.find(space, REFERENCES, "byTicket", vec![Value::from(id)])).unwrap()
}

#[test]
fn a_ticket_of_a_held_space_named_by_its_ids_is_cited_and_resolves_ok() {
    let repo = Repo::new("ticket-ref-ids");
    let second = Second::new(&repo);
    let target = create(&second.opened(&repo), new("feature", "Elsewhere"));
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Citing"));
    let me = repo.list().remove(0).member;

    let cited = refer(
        &opened,
        &ticket.key,
        cites(&format!("{}/{}", second.space, target.id)),
    )
    .unwrap();

    assert_eq!(
        cited.references,
        [Reference {
            kind: "cites".to_owned(),
            space: second.space.clone(),
            id: target.id.clone(),
            label: Some(format!("{} Elsewhere", target.key)),
            state: "ok".to_owned(),
        }]
    );
    let objects = stored(&opened, &ticket.id);
    assert_eq!(objects.len(), 1);
    assert_eq!(
        objects[0].get::<&str>("createdBy").unwrap(),
        Some(me.as_str())
    );
    assert!(objects[0].get::<&str>("createdAt").unwrap().is_some());
    assert_eq!(
        block_on(tickets::show(&opened, &ticket.key)).unwrap(),
        cited
    );
}

#[test]
fn a_key_of_another_held_space_is_resolved_there() {
    let repo = Repo::new("ticket-ref-key");
    let second = Second::new(&repo);
    let target = create(&second.opened(&repo), new("feature", "Elsewhere"));
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Citing"));

    let cited = refer(&opened, &ticket.key, cites(&target.key)).unwrap();

    assert_eq!(cited.references.len(), 1);
    assert_eq!(cited.references[0].space, second.space);
    assert_eq!(cited.references[0].id, target.id);
    assert_eq!(cited.references[0].state, "ok");
}

#[test]
fn a_ticket_of_a_space_the_reader_does_not_hold_is_not_accessible_with_its_label() {
    let repo = Repo::new("ticket-ref-not-held");
    let other = Repo::new("ticket-ref-not-held-other");
    let target = create(&other.opened(), new("feature", "Far away"));
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Citing"));
    let reference = NewReference {
        label: Some("nocentraldb ka.12".to_owned()),
        ..cites(&format!("{}/{}", other.space, target.id))
    };

    let cited = refer(&opened, &ticket.key, reference).unwrap();

    assert_eq!(
        cited.references,
        [Reference {
            kind: "cites".to_owned(),
            space: other.space.clone(),
            id: target.id.clone(),
            label: Some("nocentraldb ka.12".to_owned()),
            state: "not_accessible".to_owned(),
        }]
    );
}

#[test]
fn a_target_a_held_space_does_not_hold_is_missing() {
    let repo = Repo::new("ticket-ref-missing");
    let second = Second::new(&repo);
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Citing"));
    let absent = "0123456789abcdef0123456789abcdef";

    let cited = refer(
        &opened,
        &ticket.key,
        cites(&format!("{}/{absent}", second.space)),
    )
    .unwrap();

    assert_eq!(cited.references[0].state, "missing");
    assert_eq!(cited.references[0].label, None);
}

#[test]
fn remove_deletes_the_reference_object() {
    let repo = Repo::new("ticket-ref-remove");
    let second = Second::new(&repo);
    let target = create(&second.opened(&repo), new("feature", "Elsewhere"));
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Citing"));
    let named = format!("{}/{}", second.space, target.id);
    refer(&opened, &ticket.key, cites(&named)).unwrap();
    let written = stored(&opened, &ticket.id).remove(0).id();

    let removed = refer(
        &opened,
        &ticket.key,
        NewReference {
            remove: true,
            ..cites(&named)
        },
    )
    .unwrap();

    assert_eq!(removed.references, []);
    assert!(stored(&opened, &ticket.id).is_empty());
    let (space, _) = &opened.spaces()[0];
    let object = block_on(opened.get(space, REFERENCES, written))
        .unwrap()
        .expect("a deleted object stays readable by its id");
    assert!(object.deleted());
}

#[test]
fn removing_a_reference_the_ticket_does_not_have_is_not_found() {
    let repo = Repo::new("ticket-ref-remove-none");
    let second = Second::new(&repo);
    let target = create(&second.opened(&repo), new("feature", "Elsewhere"));
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Citing"));

    let refused = refer(
        &opened,
        &ticket.key,
        NewReference {
            remove: true,
            ..cites(&format!("{}/{}", second.space, target.id))
        },
    );

    assert!(matches!(refused, Err(TicketError::NoReference { .. })));
}

#[test]
fn a_second_cite_of_one_target_writes_no_second_object_and_takes_a_new_label() {
    let repo = Repo::new("ticket-ref-twice");
    let second = Second::new(&repo);
    let target = create(&second.opened(&repo), new("feature", "Elsewhere"));
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Citing"));
    let named = format!("{}/{}", second.space, target.id);
    refer(&opened, &ticket.key, cites(&named)).unwrap();

    let again = refer(
        &opened,
        &ticket.key,
        NewReference {
            label: Some("second ka.1".to_owned()),
            ..cites(&named)
        },
    )
    .unwrap();

    assert_eq!(stored(&opened, &ticket.id).len(), 1);
    assert_eq!(again.references[0].label.as_deref(), Some("second ka.1"));
}

#[test]
fn serves_is_refused_until_goals_are_targets() {
    let repo = Repo::new("ticket-ref-serves");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Serving"));

    let refused = refer(
        &opened,
        &ticket.key,
        NewReference {
            kind: "serves".to_owned(),
            ..cites("cb.3")
        },
    );

    assert_eq!(refused, Err(TicketError::ServesNotYet));
    assert!(stored(&opened, &ticket.id).is_empty());
}

#[test]
fn a_ticket_of_the_own_space_is_refused() {
    let repo = Repo::new("ticket-ref-own");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Citing"));
    let other = create(&opened, new("feature", "Neighbour"));

    let refused = refer(
        &opened,
        &ticket.key,
        cites(&format!("{}/{}", repo.space, other.id)),
    );

    assert!(matches!(refused, Err(TicketError::CitesOwnSpace { .. })));
}

#[test]
fn a_key_no_other_held_space_has_is_not_found() {
    let repo = Repo::new("ticket-ref-no-key");
    let _second = Second::new(&repo);
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Citing"));

    let refused = refer(&opened, &ticket.key, cites("qq.9"));

    assert!(matches!(
        refused,
        Err(TicketError::Key(KeyError::KeyNotFound { .. }))
    ));
}

#[test]
fn a_blank_label_or_a_label_on_a_removal_is_refused() {
    let repo = Repo::new("ticket-ref-label");
    let second = Second::new(&repo);
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Citing"));
    let named = format!("{}/0123456789abcdef0123456789abcdef", second.space);

    let blank = refer(
        &opened,
        &ticket.key,
        NewReference {
            label: Some(" ".to_owned()),
            ..cites(&named)
        },
    );
    let removal = refer(
        &opened,
        &ticket.key,
        NewReference {
            label: Some("x".to_owned()),
            remove: true,
            ..cites(&named)
        },
    );

    assert!(matches!(blank, Err(TicketError::NotOneLine { .. })));
    assert_eq!(removal, Err(TicketError::LabelOnRemoval));
    assert!(stored(&opened, &ticket.id).is_empty());
}

#[test]
fn a_target_the_coordination_space_names_is_labelled_with_its_repository_name() {
    let repo = Repo::new("ticket-ref-named");
    let second = Second::new(&repo);
    let target = create(&second.opened(&repo), new("feature", "Elsewhere"));
    let mut elsewhere = second.opened(&repo);
    let coordination = block_on(requests::create(&mut elsewhere, Some("second")))
        .unwrap()
        .coordination;
    drop(elsewhere);
    let mut joining = repo.opened();
    block_on(requests::join(&mut joining, coordination, Some("first"))).unwrap();
    drop(joining);
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Citing"));

    let cited = refer(&opened, &ticket.key, cites(&target.key)).unwrap();

    assert_eq!(
        cited.references[0].label,
        Some(format!("second {}", target.key))
    );
}
