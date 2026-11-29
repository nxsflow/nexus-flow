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

#[test]
fn a_label_filter_finds_its_tickets_by_a_walk_closed_ones_included() {
    let checkout = Checkout::new("list-label");
    let opened = checkout.opened();
    let cli = make(&opened, "feature", "CLI", |t| {
        t.labels = vec!["cli".to_owned()]
    });
    let both = make(&opened, "feature", "Both", |t| {
        t.labels = vec!["rfc".to_owned(), "cli".to_owned()];
    });
    let closed = make(&opened, "chore", "Closed", |t| {
        t.labels = vec!["cli".to_owned()]
    });
    checkout.close(&opened, &closed.id, "done");
    make(&opened, "feature", "None", |_| {});
    let label = |l: &str| TicketQuery {
        label: Some(l.to_owned()),
        ..TicketQuery::default()
    };

    assert_eq!(keys(&opened, label("cli")), of(&[&cli, &both, &closed]));
    assert_eq!(keys(&opened, label("rfc")), of(&[&both]));
    assert!(keys(&opened, label("ui")).is_empty());
}

#[test]
fn the_owners_queue_is_the_open_questions_and_the_open_tickets_the_owners_account_holds() {
    // "Open" is the status `open`, as v1's status filter reads it (the owner, NEX-256): a
    // question or task in progress is not in the queue.
    let checkout = Checkout::new("list-owner");
    let opened = checkout.opened();
    let owner = block_on(nexus_flow_store::members::list(&opened))
        .unwrap()
        .into_iter()
        .find(|m| m.role.as_deref() == Some("owner"))
        .expect("the device that created the space is the owner");
    let account = format!("account:{}", owner.account);
    let question = make(&opened, "question", "Which one?", |_| {});
    let asked = make(&opened, "question", "Being answered", |_| {});
    checkout.set(&opened, &asked.id, "status", "in_progress");
    let answered = make(&opened, "question", "Answered", |_| {});
    checkout.close(&opened, &answered.id, "done");
    let archived = make(&opened, "question", "Archived", |_| {});
    checkout.set(&opened, &archived.id, "archivedAt", "2026-11-28T10:00:00Z");
    let task = make(&opened, "chore", "Set up the relay", |t| {
        t.assignee = Some(account.clone());
    });
    let started = make(&opened, "chore", "Started", |t| {
        t.assignee = Some(account.clone())
    });
    checkout.set(&opened, &started.id, "status", "in_progress");
    let done = make(&opened, "chore", "Done", |t| {
        t.assignee = Some(account.clone())
    });
    checkout.close(&opened, &done.id, "done");
    make(&opened, "chore", "Someone else's", |t| {
        t.assignee = Some("account:someone".to_owned());
    });
    make(&opened, "feature", "Nobody's", |_| {});

    assert_eq!(
        keys(
            &opened,
            TicketQuery {
                owner: true,
                ..TicketQuery::default()
            }
        ),
        of(&[&question, &task]),
        "{} and {} are in progress",
        asked.key,
        started.key
    );
    assert_eq!(
        keys(
            &opened,
            TicketQuery {
                owner: true,
                types: vec!["question".to_owned()],
                ..TicketQuery::default()
            }
        ),
        of(&[&question]),
        "the queue combines with the other filters"
    );
}

#[test]
fn sort_rank_orders_by_status_priority_type_due_and_key() {
    let checkout = Checkout::new("list-rank");
    let opened = checkout.opened();
    let priority = |p: &str| Some(p.to_owned());
    let plain = make(&opened, "feature", "Plain", |t| t.priority = priority("P2"));
    let started = make(&opened, "feature", "Started", |t| {
        t.priority = priority("P3")
    });
    checkout.set(&opened, &started.id, "status", "in_progress");
    let bug = make(&opened, "bug", "A bug", |t| t.priority = priority("P2"));
    let unset = make(&opened, "chore", "No priority", |_| {});
    let due_later = make(&opened, "feature", "Due later", |t| {
        t.priority = priority("P2");
        t.due = Some("2026-12-01".to_owned());
    });
    let urgent = make(&opened, "feature", "Urgent", |t| {
        t.priority = priority("P0")
    });
    let due_sooner = make(&opened, "feature", "Due sooner", |t| {
        t.priority = priority("P2");
        t.due = Some("2026-11-30T12:00:00Z".to_owned());
    });
    let closed = make(&opened, "feature", "Closed", |t| {
        t.priority = priority("P0")
    });
    checkout.close(&opened, &closed.id, "done");
    let twin = make(&opened, "feature", "Plain too", |t| {
        t.priority = priority("P2")
    });
    let sort = |s: &str| TicketQuery {
        sort: Some(s.to_owned()),
        ..TicketQuery::default()
    };

    assert_eq!(
        keys(&opened, sort("rank")),
        of(&[
            &started,
            &urgent,
            &bug,
            &due_sooner,
            &due_later,
            &plain,
            &twin,
            &unset,
            &closed
        ]),
        "claimed work first, an unset priority after P4, no due date after every one"
    );
    assert_eq!(
        keys(&opened, sort("id")),
        keys(&opened, TicketQuery::default())
    );
    assert!(matches!(
        block_on(tickets::list(&opened, sort("priority"))).unwrap_err(),
        TicketError::NotASort { .. }
    ));
}
