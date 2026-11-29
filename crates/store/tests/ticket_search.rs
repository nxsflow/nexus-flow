//! Searching tickets (RFC 0002, "Commands, JSON and the seam", `search`; "Indexes"): a
//! case-insensitive substring match over each ticket's title, description, design, acceptance
//! criteria and notes, as v1's `nxf search` matched them. Deleted and archived tickets are not
//! found. The matches come grouped as v1 grouped them: the ready and claimed tickets, then the
//! blocked, then the deferred, then the closed, each in its lane's order. The texts are read
//! from a cache under `derived/<member id>/`, rebuilt when the tickets and notes it was built
//! from change, and deleting it changes no answer (RFC 0001, "Derived state").

mod common;

use std::fs;

use common::block_on;
use common::checkout::Checkout;
use nexus_flow_store::opened::Opened;
use nexus_flow_store::tickets::{self, NewNote, NewTicket, Ticket};

/// A ticket titled `title`, with what `more` sets besides.
fn make(opened: &Opened, title: &str, more: impl FnOnce(&mut NewTicket)) -> Ticket {
    let mut new = NewTicket {
        kind: "feature".to_owned(),
        title: title.to_owned(),
        description: "Why it exists".to_owned(),
        ..NewTicket::default()
    };
    more(&mut new);
    block_on(tickets::create(opened, new)).unwrap()
}

fn note(opened: &Opened, key: &str, body: &str) {
    block_on(tickets::note(
        opened,
        NewNote {
            ticket: key.to_owned(),
            body: body.to_owned(),
            reply_to: None,
        },
    ))
    .unwrap();
}

/// The keys `text` finds, in the order found.
fn found(opened: &Opened, text: &str) -> Vec<String> {
    block_on(tickets::search(opened, text))
        .unwrap()
        .into_iter()
        .map(|t| t.key)
        .collect()
}

fn of(tickets: &[&Ticket]) -> Vec<String> {
    tickets.iter().map(|t| t.key.clone()).collect()
}

#[test]
fn search_matches_title_description_design_criteria_and_notes_ignoring_case() {
    let checkout = Checkout::new("search-fields");
    let opened = checkout.opened();
    let title = make(&opened, "The Needle in the title", |_| {});
    let description = make(&opened, "Second", |t| {
        t.description = "A NEEDLE in the description".to_owned();
    });
    let design = make(&opened, "Third", |t| t.design = Some("needles".to_owned()));
    let criteria = make(&opened, "Fourth", |t| {
        t.completion_criterion = Some("finds the nEEdle".to_owned());
    });
    let noted = make(&opened, "Fifth", |_| {});
    note(&opened, &noted.key, "a note with a needle");
    let _other = make(&opened, "Nothing here", |_| {});

    let mut keys = found(&opened, "neeDLE");
    keys.sort();

    let mut expected = of(&[&title, &description, &design, &criteria, &noted]);
    expected.sort();
    assert_eq!(keys, expected);
}

#[test]
fn search_finds_each_ticket_once_with_the_record_of_list() {
    let checkout = Checkout::new("search-record");
    let opened = checkout.opened();
    let ticket = make(&opened, "needle and needle", |t| {
        t.description = "needle".to_owned();
    });
    note(&opened, &ticket.key, "needle");

    let hits = block_on(tickets::search(&opened, "needle")).unwrap();

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].key, ticket.key);
    assert_eq!(hits[0].derived.ready, Some(true));
    assert!(hits[0].notes.is_empty(), "list's record leaves notes empty");
    assert_eq!(
        hits[0].description, "",
        "list's record leaves the texts empty"
    );
}

#[test]
fn search_leaves_out_deleted_and_archived_tickets() {
    let checkout = Checkout::new("search-gone");
    let opened = checkout.opened();
    let kept = make(&opened, "needle kept", |_| {});
    let deleted = make(&opened, "needle deleted", |_| {});
    let archived = make(&opened, "needle archived", |_| {});
    checkout.delete(&opened, &deleted.id);
    checkout.set(&opened, &archived.id, "archivedAt", "2026-11-28T09:00:00Z");

    assert_eq!(found(&opened, "needle"), of(&[&kept]));
}

#[test]
fn search_groups_the_matches_by_lane_as_v1_did() {
    let checkout = Checkout::new("search-lanes");
    let opened = checkout.opened();
    let blocker = make(&opened, "Holds it up", |_| {});
    let closed_old = make(&opened, "needle closed first", |_| {});
    checkout.close(&opened, &closed_old.id, "done");
    let closed_new = make(&opened, "needle closed last", |_| {});
    checkout.close(&opened, &closed_new.id, "done");
    checkout.set(&opened, &closed_new.id, "closedAt", "2026-11-29T09:00:00Z");
    let deferred = make(&opened, "needle deferred", |t| {
        t.defer_until = Some("2099-01-01".to_owned());
    });
    let blocked = make(&opened, "needle blocked", |t| {
        t.depends_on = vec![blocker.key.clone()];
    });
    let ready = make(&opened, "needle ready", |t| {
        t.priority = Some("P2".to_owned())
    });
    let claimed = make(&opened, "needle claimed", |t| {
        t.priority = Some("P0".to_owned())
    });
    block_on(tickets::claim(&opened, &claimed.key, None)).unwrap();

    assert_eq!(
        found(&opened, "needle"),
        of(&[
            &claimed,
            &ready,
            &blocked,
            &deferred,
            &closed_new,
            &closed_old
        ])
    );
}

#[test]
fn a_new_note_is_found_after_the_next_search() {
    let checkout = Checkout::new("search-new-note");
    let opened = checkout.opened();
    let ticket = make(&opened, "First", |_| {});
    assert_eq!(found(&opened, "haystack"), Vec::<String>::new());

    note(&opened, &ticket.key, "found in the haystack");

    assert_eq!(found(&opened, "haystack"), of(&[&ticket]));
}

#[test]
fn a_changed_text_is_found_after_the_next_search() {
    let checkout = Checkout::new("search-changed");
    let opened = checkout.opened();
    let ticket = make(&opened, "First", |_| {});
    assert_eq!(found(&opened, "haystack"), Vec::<String>::new());

    checkout.set(&opened, &ticket.id, "description", "now a haystack");

    assert_eq!(found(&opened, "haystack"), of(&[&ticket]));
}

#[test]
fn the_search_cache_lives_under_derived_and_deleting_it_changes_no_answer() {
    let checkout = Checkout::new("search-cache");
    let opened = checkout.opened();
    let ticket = make(&opened, "needle", |_| {});
    note(&opened, &ticket.key, "and a haystack");
    let first = block_on(tickets::search(&opened, "haystack")).unwrap();
    let derived = checkout.data.root().join("derived");
    let members: Vec<_> = fs::read_dir(&derived)
        .expect("the search wrote its cache under derived/")
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(members.len(), 1, "one member's folder: {members:?}");
    assert!(
        members[0].join("search").is_file(),
        "derived/<member id>/search: {members:?}"
    );

    fs::remove_dir_all(&derived).unwrap();

    assert_eq!(
        block_on(tickets::search(&opened, "haystack")).unwrap(),
        first
    );
    assert_eq!(found(&opened, "needle"), of(&[&ticket]));
}

#[test]
fn a_cache_that_cannot_be_read_is_rebuilt() {
    let checkout = Checkout::new("search-garbled");
    let opened = checkout.opened();
    let ticket = make(&opened, "needle", |_| {});
    assert_eq!(found(&opened, "needle"), of(&[&ticket]));
    let derived = checkout.data.root().join("derived");
    let member = fs::read_dir(&derived)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(member.join("search"), "not a cache\n\u{1}\t\\").unwrap();

    assert_eq!(found(&opened, "needle"), of(&[&ticket]));
}

#[test]
fn a_ticket_under_a_blocked_epic_is_found_with_the_blocked_ones() {
    let checkout = Checkout::new("search-blocked-epic");
    let opened = checkout.opened();
    let blocker = make(&opened, "Holds it up", |_| {});
    let epic = block_on(tickets::create(
        &opened,
        NewTicket {
            kind: "epic".to_owned(),
            title: "The epic".to_owned(),
            description: "Why it exists".to_owned(),
            depends_on: vec![blocker.key.clone()],
            ..NewTicket::default()
        },
    ))
    .unwrap();
    let child = make(&opened, "needle child", |t| {
        t.parent = Some(epic.key.clone())
    });
    let ready = make(&opened, "needle ready", |_| {});

    assert_eq!(found(&opened, "needle"), of(&[&ready, &child]));
}

#[test]
fn an_open_ticket_whose_readiness_is_not_known_comes_after_the_deferred_ones() {
    let checkout = Checkout::new("search-unknown");
    let opened = checkout.opened();
    let closed = make(&opened, "needle closed", |_| {});
    let done = checkout.done(&opened, "Done but maybe not on main");
    checkout.close(&opened, &closed.id, "canceled");
    let unknown = make(&opened, "needle unknown", |t| {
        t.depends_on = vec![done.key.clone()];
    });
    let deferred = make(&opened, "needle deferred", |t| {
        t.defer_until = Some("2099-01-01".to_owned());
    });

    let without = checkout.without_checkout();

    assert_eq!(
        found(&without, "needle"),
        of(&[&deferred, &unknown, &closed])
    );
}
