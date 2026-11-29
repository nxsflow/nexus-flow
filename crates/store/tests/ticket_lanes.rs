//! The lanes (RFC 0002, "Derived state", "Commands, JSON and the seam"): `next`, `ready`,
//! `blocked`, `deferred`, `closed`, `archived` and `recap`, each a [`TicketQuery`] with its
//! `lane`, with v1's flags. `next(now)` holds the ready tickets and the claimed ones that nothing
//! blocks or defers, tiered as v1 tiers it: the claimed work that can close now, then each
//! started epic with its open children, then the rest; within a tier, the `next` order. `closed`
//! and `archived` list newest first, `recap` the newest closes with the archived ones.

mod common;

use common::block_on;
use common::checkout::Checkout;
use nexus_flow_store::opened::Opened;
use nexus_flow_store::tickets::{self, NewTicket, Ticket, TicketError, TicketQuery};

/// A time long after every test's `now`.
const LATER: &str = "2099-01-01";

/// The `now` the tests read the lanes at.
const NOW: &str = "2026-12-01T00:00:00Z";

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

fn priority(p: &str) -> Option<String> {
    Some(p.to_owned())
}

/// The lane `lane` at [`NOW`], with what `more` sets besides.
fn lane(lane: &str, more: impl FnOnce(&mut TicketQuery)) -> TicketQuery {
    let mut query = TicketQuery {
        lane: Some(lane.to_owned()),
        now: Some(NOW.to_owned()),
        ..TicketQuery::default()
    };
    more(&mut query);
    query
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

/// A board with every tier of `next` and every ticket `next` leaves out.
struct Board {
    leaf: Ticket,
    finished: Ticket,
    epic_a: Ticket,
    a1: Ticket,
    a2: Ticket,
    epic_b: Ticket,
    b1: Ticket,
    lone: Ticket,
    urgent: Ticket,
    bug: Ticket,
    due: Ticket,
    unset: Ticket,
    open_epic: Ticket,
    open_child: Ticket,
    blocker: Ticket,
}

fn board(checkout: &Checkout, opened: &Opened) -> Board {
    let started = |t: &Ticket| checkout.set(opened, &t.id, "status", "in_progress");
    let child = |kind: &str, title: &str, epic: &Ticket, p: Option<&str>| {
        make(opened, kind, title, |t| {
            t.parent = Some(epic.key.clone());
            t.priority = p.map(str::to_owned);
        })
    };
    let leaf = make(opened, "feature", "Claimed leaf", |t| {
        t.priority = priority("P3")
    });
    started(&leaf);
    let finished = make(opened, "epic", "Finished epic", |t| {
        t.priority = priority("P1")
    });
    started(&finished);
    let gone = child("chore", "Done child", &finished, None);
    checkout.close(opened, &gone.id, "canceled");
    let epic_a = make(opened, "epic", "Started A", |t| t.priority = priority("P2"));
    started(&epic_a);
    let a2 = child("bug", "A, second", &epic_a, Some("P3"));
    let a1 = child("feature", "A, first", &epic_a, Some("P1"));
    let blocker = make(opened, "chore", "Blocker", |t| t.priority = priority("P4"));
    let a3 = child("feature", "A, blocked", &epic_a, Some("P0"));
    checkout.add_dep(opened, &a3.id, &blocker.id);
    let epic_b = make(opened, "epic", "Started B", |t| t.priority = priority("P0"));
    started(&epic_b);
    let b1 = child("chore", "B, only", &epic_b, None);
    let lone = make(opened, "epic", "Lone header", |t| {
        t.priority = priority("P4")
    });
    started(&lone);
    make(opened, "feature", "Lone, deferred", |t| {
        t.parent = Some(lone.key.clone());
        t.defer_until = Some(LATER.to_owned());
    });
    let urgent = make(opened, "feature", "Urgent", |t| t.priority = priority("P0"));
    let bug = make(opened, "bug", "A bug", |t| t.priority = priority("P2"));
    let due = make(opened, "feature", "Due", |t| {
        t.priority = priority("P2");
        t.due = Some("2026-12-10".to_owned());
    });
    let unset = make(opened, "chore", "No priority", |_| {});
    let open_epic = make(opened, "epic", "Not started", |t| {
        t.priority = priority("P1")
    });
    let open_child = child("feature", "Its child", &open_epic, Some("P1"));
    let closed = make(opened, "feature", "Closed", |t| t.priority = priority("P0"));
    checkout.close(opened, &closed.id, "canceled");
    let archived = make(opened, "feature", "Archived", |t| {
        t.priority = priority("P0")
    });
    checkout.set(opened, &archived.id, "archivedAt", "2026-11-28T10:00:00Z");
    let held_up = make(opened, "feature", "Claimed, blocked", |t| {
        t.priority = priority("P0");
        t.depends_on = vec![blocker.key.clone()];
    });
    started(&held_up);
    let later = make(opened, "feature", "Claimed, deferred", |t| {
        t.priority = priority("P0");
        t.defer_until = Some(LATER.to_owned());
    });
    started(&later);
    Board {
        leaf,
        finished,
        epic_a,
        a1,
        a2,
        epic_b,
        b1,
        lone,
        urgent,
        bug,
        due,
        unset,
        open_epic,
        open_child,
        blocker,
    }
}

#[test]
fn next_tiers_closeable_work_then_each_started_epic_with_its_children_then_the_rest() {
    let checkout = Checkout::new("lanes-next");
    let opened = checkout.opened();
    let b = board(&checkout, &opened);

    assert_eq!(
        keys(&opened, lane("next", |_| {})),
        of(&[
            // Claimed work that can close now: no child is open or in progress.
            &b.finished,
            &b.leaf,
            // Each started epic, by its own rank, with its ready children below it.
            &b.epic_b,
            &b.b1,
            &b.epic_a,
            &b.a1,
            &b.a2,
            &b.lone,
            // The rest: priority, an unset one after P4, type order, due date, key.
            &b.urgent,
            &b.open_epic,
            &b.open_child,
            &b.bug,
            &b.due,
            &b.blocker,
            &b.unset,
        ]),
        "closed, archived, blocked and deferred tickets are left out, claimed or not"
    );
    let mut flat = keys(&opened, lane("next", |_| {}));
    flat.sort_by_key(|k| k.split('.').nth(1).unwrap().parse::<u64>().unwrap());
    assert_eq!(
        keys(&opened, lane("next", |q| q.sort = Some("id".to_owned()))),
        flat,
        "--sort id is the same tickets, untiered, in key order"
    );
    assert_eq!(
        keys(
            &opened,
            lane("next", |q| q.within = Some(b.epic_a.key.clone()))
        ),
        of(&[&b.a1, &b.a2]),
        "--in narrows next without re-ranking it"
    );
    assert_eq!(
        keys(&opened, lane("next", |q| q.types = vec!["epic".to_owned()])),
        of(&[&b.finished, &b.epic_b, &b.epic_a, &b.lone, &b.open_epic])
    );
}

#[test]
fn ready_blocked_and_deferred_are_the_lanes_of_the_open_tickets_at_now() {
    let checkout = Checkout::new("lanes-open");
    let opened = checkout.opened();
    let blocker = make(&opened, "chore", "Blocker", |t| t.priority = priority("P3"));
    let blocked = make(&opened, "feature", "Blocked", |t| {
        t.priority = priority("P1");
        t.depends_on = vec![blocker.key.clone()];
    });
    let blocked_bug = make(&opened, "bug", "Blocked bug", |t| {
        t.priority = priority("P1");
        t.depends_on = vec![blocker.key.clone()];
    });
    let soon = make(&opened, "feature", "Soon", |t| {
        t.priority = priority("P4");
        t.defer_until = Some("2026-12-05".to_owned());
    });
    let much_later = make(&opened, "feature", "Much later", |t| {
        t.priority = priority("P0");
        t.defer_until = Some("2027-03-01T09:00:00Z".to_owned());
    });
    let urgent = make(&opened, "bug", "Urgent", |t| t.priority = priority("P0"));
    let started = make(&opened, "feature", "Started", |_| {});
    checkout.set(&opened, &started.id, "status", "in_progress");

    assert_eq!(
        keys(&opened, lane("ready", |_| {})),
        of(&[&urgent, &blocker]),
        "ready holds the open tickets only, in the next order"
    );
    assert_eq!(
        keys(&opened, lane("blocked", |_| {})),
        of(&[&blocked_bug, &blocked]),
        "blocked ranks by default"
    );
    assert_eq!(
        keys(&opened, lane("deferred", |_| {})),
        of(&[&soon, &much_later]),
        "deferred lists the soonest defer date first"
    );
    assert_eq!(
        keys(
            &opened,
            lane("deferred", |q| q.sort = Some("rank".to_owned()))
        ),
        of(&[&much_later, &soon])
    );
    let later = |q: &mut TicketQuery| q.now = Some("2027-01-01T00:00:00Z".to_owned());
    assert_eq!(
        keys(&opened, lane("deferred", later)),
        of(&[&much_later]),
        "now sets the defer boundary"
    );
    assert_eq!(
        keys(&opened, lane("ready", later)),
        of(&[&urgent, &blocker, &soon])
    );
}

#[test]
fn closed_lists_newest_close_first_without_the_archived_and_recap_with_them() {
    let checkout = Checkout::new("lanes-closed");
    let opened = checkout.opened();
    let closed_at = |title: &str, at: &str| {
        let t = make(&opened, "feature", title, |_| {});
        checkout.close(&opened, &t.id, "canceled");
        checkout.set(&opened, &t.id, "closedAt", at);
        t
    };
    let oldest = closed_at("Oldest", "2026-11-01T09:00:00Z");
    let newest = closed_at("Newest", "2026-11-27T09:00:00Z");
    let middle = closed_at("Middle", "2026-11-15T09:00:00Z");
    let archived = closed_at("Archived", "2026-11-20T09:00:00Z");
    checkout.set(&opened, &archived.id, "archivedAt", "2026-11-21T09:00:00Z");
    make(&opened, "feature", "Open", |_| {});

    assert_eq!(
        keys(&opened, lane("closed", |_| {})),
        of(&[&newest, &middle, &oldest])
    );
    assert_eq!(
        keys(&opened, lane("closed", |q| q.sort = Some("id".to_owned()))),
        of(&[&oldest, &newest, &middle])
    );
    assert_eq!(
        keys(&opened, lane("recap", |_| {})),
        of(&[&newest, &archived, &middle, &oldest]),
        "recap includes the archived tickets"
    );
    assert_eq!(
        keys(
            &opened,
            lane("recap", |q| {
                q.since = Some("2026-11-15".to_owned());
                q.limit = Some(2);
            })
        ),
        of(&[&newest, &archived]),
        "--since keeps the closes from that time on, --limit the newest of them"
    );
}

#[test]
fn archived_lists_every_archived_ticket_newest_archive_first() {
    let checkout = Checkout::new("lanes-archived");
    let opened = checkout.opened();
    let first = make(&opened, "feature", "First", |_| {});
    checkout.set(&opened, &first.id, "archivedAt", "2026-11-02T09:00:00Z");
    let second = make(&opened, "bug", "Second", |_| {});
    checkout.close(&opened, &second.id, "canceled");
    checkout.set(&opened, &second.id, "archivedAt", "2026-11-20T09:00:00Z");
    make(&opened, "feature", "Not archived", |_| {});

    assert_eq!(
        keys(&opened, lane("archived", |_| {})),
        of(&[&second, &first]),
        "any status"
    );
    assert_eq!(
        keys(
            &opened,
            lane("archived", |q| q.sort = Some("rank".to_owned()))
        ),
        of(&[&first, &second]),
        "an open ticket ranks before a closed one"
    );
}

#[test]
fn a_lane_refuses_what_v1_refused_for_it() {
    let checkout = Checkout::new("lanes-refused");
    let opened = checkout.opened();
    let refused = |query: TicketQuery| block_on(tickets::list(&opened, query)).unwrap_err();

    assert!(matches!(
        refused(lane("queue", |_| {})),
        TicketError::NotALane { .. }
    ));
    for (name, sort) in [
        ("next", "defer"),
        ("ready", "closed"),
        ("blocked", "defer"),
        ("deferred", "closed"),
        ("closed", "archived"),
        ("archived", "defer"),
        ("recap", "id"),
    ] {
        assert!(
            matches!(
                refused(lane(name, |q| q.sort = Some(sort.to_owned()))),
                TicketError::NotASort { .. }
            ),
            "{name} --sort {sort}"
        );
    }
    assert!(matches!(
        refused(lane("next", |q| q.now = Some("tomorrow".to_owned()))),
        TicketError::NotATime { field: "now", .. }
    ));
    assert!(matches!(
        refused(lane("recap", |q| q.since = Some("last week".to_owned()))),
        TicketError::NotATime { field: "since", .. }
    ));
}

#[test]
fn next_is_the_next_lane() {
    let checkout = Checkout::new("lanes-next-fn");
    let opened = checkout.opened();
    make(&opened, "feature", "Ready", |_| {});
    let query = TicketQuery {
        now: Some(NOW.to_owned()),
        ..TicketQuery::default()
    };

    assert_eq!(
        block_on(tickets::next(&opened, query.clone())).unwrap(),
        block_on(tickets::list(&opened, lane("next", |_| {}))).unwrap()
    );
}

#[test]
fn next_leaves_out_the_children_of_a_blocked_epic_and_only_next_does() {
    let checkout = Checkout::new("lanes-blocked-epic");
    let opened = checkout.opened();
    let blocker = make(&opened, "chore", "Blocker", |_| {});
    let epic = make(&opened, "epic", "Blocked epic", |t| {
        t.depends_on = vec![blocker.key.clone()];
    });
    let open = make(&opened, "feature", "Open child", |t| {
        t.parent = Some(epic.key.clone())
    });
    let started = make(&opened, "bug", "Claimed child", |t| {
        t.parent = Some(epic.key.clone())
    });
    checkout.set(&opened, &started.id, "status", "in_progress");
    let free = make(&opened, "epic", "Free epic", |_| {});
    let free_child = make(&opened, "feature", "Free child", |t| {
        t.parent = Some(free.key.clone())
    });

    assert_eq!(
        keys(&opened, lane("next", |_| {})),
        of(&[&free, &free_child, &blocker]),
        "neither the blocked epic nor its children, open or claimed"
    );
    assert_eq!(
        keys(&opened, lane("next", |q| q.sort = Some("id".to_owned()))),
        of(&[&blocker, &free, &free_child]),
        "untiered too"
    );
    assert_eq!(
        keys(&opened, lane("ready", |_| {})),
        of(&[&free, &open, &free_child, &blocker]),
        "ready judges each ticket on its own"
    );
    assert_eq!(keys(&opened, lane("blocked", |_| {})), of(&[&epic]));
}
