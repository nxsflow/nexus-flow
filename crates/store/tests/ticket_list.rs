//! `tickets::list` (RFC 0002, "Commands, JSON and the seam", `list`; "Indexes"): the unarchived
//! tickets of the repository space, in key order, narrowed by status, type, epic and assignee.
//! Each ticket carries the fields and the derived state `show` gives it; `show`'s additions are
//! left empty. An archived or deleted ticket is never listed.

mod common;

use common::block_on;
use common::checkout::Checkout;
use nexus_flow_store::opened::Opened;
use nexus_flow_store::tickets::{self, NewTicket, Ticket, TicketError, TicketQuery};

/// A ticket of `kind` titled `title`, with what `more` sets besides.
fn make(opened: &Opened, kind: &str, title: &str, more: impl FnOnce(&mut NewTicket)) -> Ticket {
    let mut new = NewTicket {
        kind: kind.to_owned(),
        title: title.to_owned(),
        description: "Why it exists".to_owned(),
        ..NewTicket::default()
    };
    more(&mut new);
    block_on(tickets::create(opened, new)).unwrap()
}

/// The keys `query` lists, in the order listed.
fn keys(opened: &Opened, query: TicketQuery) -> Vec<String> {
    block_on(tickets::list(opened, query))
        .unwrap()
        .items
        .into_iter()
        .map(|t| t.key)
        .collect()
}

fn of(tickets: &[&Ticket]) -> Vec<String> {
    tickets.iter().map(|t| t.key.clone()).collect()
}

#[test]
fn list_gives_the_unarchived_tickets_in_key_order_narrowed_by_each_filter() {
    let checkout = Checkout::new("list-filters");
    let opened = checkout.opened();
    let epic = make(&opened, "epic", "Tickets", |_| {});
    let child = make(&opened, "feature", "List them", |t| {
        t.parent = Some(epic.key.clone());
        t.assignee = Some("account:someone".to_owned());
    });
    let bug = make(&opened, "bug", "A bug", |_| {});
    let chore = make(&opened, "chore", "Closed", |_| {});
    checkout.close(&opened, &chore.id, "done");
    let archived = make(&opened, "bug", "Archived", |_| {});
    checkout.set(&opened, &archived.id, "archivedAt", "2026-11-28T10:00:00Z");
    let deleted = make(&opened, "bug", "Deleted", |_| {});
    checkout.delete(&opened, &deleted.id);
    let started = make(&opened, "feature", "Started", |_| {});
    checkout.set(&opened, &started.id, "status", "in_progress");

    assert_eq!(
        keys(&opened, TicketQuery::default()),
        of(&[&epic, &child, &bug, &chore, &started]),
        "every status, archived and deleted tickets left out"
    );
    let status = |s: &str| TicketQuery {
        status: Some(s.to_owned()),
        ..TicketQuery::default()
    };
    assert_eq!(keys(&opened, status("open")), of(&[&epic, &child, &bug]));
    assert_eq!(keys(&opened, status("in_progress")), of(&[&started]));
    assert_eq!(keys(&opened, status("closed")), of(&[&chore]));
    assert_eq!(
        keys(
            &opened,
            TicketQuery {
                types: vec!["bug".to_owned(), "chore".to_owned()],
                ..TicketQuery::default()
            }
        ),
        of(&[&bug, &chore]),
        "the types are alternatives"
    );
    assert_eq!(
        keys(
            &opened,
            TicketQuery {
                within: Some(epic.key.clone()),
                ..TicketQuery::default()
            }
        ),
        of(&[&child]),
        "--in lists the epic's children"
    );
    assert_eq!(
        keys(
            &opened,
            TicketQuery {
                assignee: Some("account:someone".to_owned()),
                ..TicketQuery::default()
            }
        ),
        of(&[&child])
    );
    assert_eq!(
        keys(
            &opened,
            TicketQuery {
                status: Some("open".to_owned()),
                types: vec!["feature".to_owned()],
                ..TicketQuery::default()
            }
        ),
        of(&[&child]),
        "the filters combine"
    );
}

#[test]
fn a_listed_ticket_carries_what_show_gives_it_and_leaves_shows_additions_empty() {
    let checkout = Checkout::new("list-fields");
    let opened = checkout.opened();
    let dep = make(&opened, "chore", "First", |_| {});
    let ticket = make(&opened, "feature", "Second", |t| {
        t.depends_on = vec![dep.key.clone()];
        t.labels = vec!["cli".to_owned()];
        t.priority = Some("P1".to_owned());
        t.design = Some("How".to_owned());
    });
    let shown = checkout.show(&opened, &ticket.key);

    let listed = block_on(tickets::list(&opened, TicketQuery::default()))
        .unwrap()
        .items
        .remove(1);

    assert_eq!(
        listed,
        Ticket {
            description: String::new(),
            design: String::new(),
            completion_criterion: String::new(),
            deps: Vec::new(),
            notes: Vec::new(),
            work: Vec::new(),
            ..shown
        }
    );
    assert_eq!(listed.derived.blocked, Some(true), "its dependency is open");
}

#[test]
fn a_filter_that_names_no_status_or_type_or_ticket_is_refused() {
    let checkout = Checkout::new("list-refused");
    let opened = checkout.opened();
    let list = |query| block_on(tickets::list(&opened, query)).unwrap_err();

    assert!(matches!(
        list(TicketQuery {
            status: Some("done".to_owned()),
            ..TicketQuery::default()
        }),
        TicketError::NotAStatus { .. }
    ));
    assert!(matches!(
        list(TicketQuery {
            types: vec!["story".to_owned()],
            ..TicketQuery::default()
        }),
        TicketError::NotAType { .. }
    ));
    assert!(matches!(
        list(TicketQuery {
            within: Some("zz.9".to_owned()),
            ..TicketQuery::default()
        }),
        TicketError::Key(_)
    ));
}
