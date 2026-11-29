//! A ticket's `ready`, `blocked` and `deferred` (RFC 0002, "Derived state"; RFC 0001, "Derived
//! state"), computed on read by an in-memory walk over `dependsOn`. A dependency is resolved when
//! it is done and on main, closed as canceled or replaced, or deleted; a done dependency that is
//! not yet on main still blocks. A caller without a checkout cannot tell whether a done dependency
//! is on main, so the readiness behind one is `null`.

mod common;

use common::checkout::Checkout;
use nexus_flow_store::opened::Opened;
use nexus_flow_store::tickets::Ticket;

/// `(ready, blocked, deferred)` of the ticket `ticket`.
fn readiness(
    checkout: &Checkout,
    opened: &Opened,
    ticket: &Ticket,
) -> (Option<bool>, Option<bool>, Option<bool>) {
    let d = checkout.show(opened, &ticket.key).derived;
    (d.ready, d.blocked, d.deferred)
}

const READY: (Option<bool>, Option<bool>, Option<bool>) = (Some(true), Some(false), Some(false));
const BLOCKED: (Option<bool>, Option<bool>, Option<bool>) = (Some(false), Some(true), Some(false));

#[test]
fn a_done_dependency_blocks_until_it_is_on_main() {
    let checkout = Checkout::new("readiness-on-main");
    let opened = checkout.opened();
    let stacked = checkout.done(&opened, "Done, not yet on main");
    let dependent = checkout.dependent(&opened, "Stacks on it", &[&stacked]);
    let free = checkout.ticket(&opened, "Depends on nothing");

    assert_eq!(readiness(&checkout, &opened, &dependent), BLOCKED);
    assert_eq!(readiness(&checkout, &opened, &free), READY);

    checkout.commit(&format!("{}: merged (#7)", stacked.key));
    assert_eq!(readiness(&checkout, &opened, &dependent), READY);
}

#[test]
fn an_open_dependency_blocks() {
    let checkout = Checkout::new("readiness-open-dep");
    let opened = checkout.opened();
    let open = checkout.ticket(&opened, "Open");
    let started = checkout.ticket(&opened, "In progress");
    checkout.set(&opened, &started.id, "status", "in_progress");

    let on_open = checkout.dependent(&opened, "Waits for the open one", &[&open]);
    let on_started = checkout.dependent(&opened, "Waits for the started one", &[&started]);

    assert_eq!(readiness(&checkout, &opened, &on_open), BLOCKED);
    assert_eq!(readiness(&checkout, &opened, &on_started), BLOCKED);
}

#[test]
fn a_canceled_replaced_or_deleted_dependency_resolves() {
    let checkout = Checkout::new("readiness-resolved");
    let opened = checkout.opened();
    let canceled = checkout.ticket(&opened, "Canceled");
    let replaced = checkout.ticket(&opened, "Replaced");
    let deleted = checkout.ticket(&opened, "Deleted");
    let dependent = checkout.dependent(
        &opened,
        "Waits for three",
        &[&canceled, &replaced, &deleted],
    );
    checkout.close(&opened, &canceled.id, "canceled");
    checkout.close(&opened, &replaced.id, "replaced");
    checkout.delete(&opened, &deleted.id);

    assert_eq!(readiness(&checkout, &opened, &dependent), READY);
}

#[test]
fn a_ticket_that_is_not_open_or_is_archived_is_neither_ready_nor_blocked_nor_deferred() {
    let checkout = Checkout::new("readiness-not-open");
    let opened = checkout.opened();
    let open = checkout.ticket(&opened, "Open");
    let started = checkout.dependent(&opened, "In progress", &[&open]);
    checkout.set(&opened, &started.id, "status", "in_progress");
    let closed = checkout.done(&opened, "Closed");
    let archived = checkout.dependent(&opened, "Archived", &[&open]);
    checkout.set(&opened, &archived.id, "archivedAt", "2026-11-28T09:00:00Z");

    let none = (Some(false), Some(false), Some(false));
    assert_eq!(readiness(&checkout, &opened, &started), none);
    assert_eq!(readiness(&checkout, &opened, &closed), none);
    assert_eq!(readiness(&checkout, &opened, &archived), none);
}

#[test]
fn without_a_checkout_readiness_behind_a_done_dependency_is_null() {
    let checkout = Checkout::new("readiness-no-checkout");
    let opened = checkout.opened();
    let merged = checkout.done(&opened, "Merged");
    let open = checkout.ticket(&opened, "Open");
    let canceled = checkout.ticket(&opened, "Canceled");
    checkout.close(&opened, &canceled.id, "canceled");
    checkout.commit(&format!("{}: merged", merged.key));
    let behind_done = checkout.dependent(&opened, "Behind a done one", &[&merged]);
    let behind_both = checkout.dependent(&opened, "Behind done and open", &[&merged, &open]);
    let behind_canceled = checkout.dependent(&opened, "Behind a canceled one", &[&canceled]);
    let free = checkout.ticket(&opened, "Depends on nothing");
    assert_eq!(readiness(&checkout, &opened, &behind_done), READY);
    drop(opened);

    let by_id = checkout.without_checkout();

    assert_eq!(
        readiness(&checkout, &by_id, &behind_done),
        (None, None, Some(false)),
        "not known whether it is ready or blocked; not deferred, since nothing defers it"
    );
    assert_eq!(
        readiness(&checkout, &by_id, &behind_both),
        BLOCKED,
        "an open dependency blocks for every reader"
    );
    assert_eq!(readiness(&checkout, &by_id, &behind_canceled), READY);
    assert_eq!(readiness(&checkout, &by_id, &free), READY);
}

#[test]
fn a_cycle_flags_every_ticket_in_it_and_removes_no_edge() {
    let checkout = Checkout::new("readiness-cycle");
    let opened = checkout.opened();
    let first = checkout.ticket(&opened, "First");
    let second = checkout.dependent(&opened, "Second", &[&first]);
    let third = checkout.dependent(&opened, "Third", &[&second]);
    checkout.add_dep(&opened, &first.id, &third.id);
    let outside = checkout.dependent(&opened, "Waits for the cycle", &[&first]);
    let own = checkout.ticket(&opened, "Depends on itself");
    checkout.add_dep(&opened, &own.id, &own.id);

    for ticket in [&first, &second, &third, &own] {
        let shown = checkout.show(&opened, &ticket.key);
        assert_eq!(shown.derived.flags, ["cycle"], "{}", ticket.title);
        assert_eq!(
            (shown.derived.ready, shown.derived.blocked),
            (Some(false), Some(true)),
            "{}",
            ticket.title
        );
        assert_eq!(shown.deps.len(), 1, "no edge is removed: {}", ticket.title);
    }
    let outside = checkout.show(&opened, &outside.key);
    assert!(
        outside.derived.flags.is_empty(),
        "it waits for the cycle, it is not in it"
    );
    assert_eq!(outside.derived.blocked, Some(true));
}

#[test]
fn a_ticket_deferred_until_after_now_is_deferred_unless_it_is_blocked() {
    let checkout = Checkout::new("readiness-deferred");
    let opened = checkout.opened();
    let deferred = |title: &str, until: &str| {
        let ticket = checkout.ticket(&opened, title);
        checkout.set(&opened, &ticket.id, "deferUntil", until);
        ticket
    };
    let later = deferred("Later", "2999-01-01T00:00:00Z");
    let later_day = deferred("A later day", "2999-01-01");
    let past = deferred("Past", "2000-01-01T09:00:00+01:00");
    let past_day = deferred("A past day", "2000-01-01");
    let open = checkout.ticket(&opened, "Open");
    let blocked = checkout.dependent(&opened, "Blocked and later", &[&open]);
    checkout.set(&opened, &blocked.id, "deferUntil", "2999-01-01");

    let deferred = (Some(false), Some(false), Some(true));
    assert_eq!(readiness(&checkout, &opened, &later), deferred);
    assert_eq!(readiness(&checkout, &opened, &later_day), deferred);
    assert_eq!(readiness(&checkout, &opened, &past), READY);
    assert_eq!(readiness(&checkout, &opened, &past_day), READY);
    assert_eq!(readiness(&checkout, &opened, &blocked), BLOCKED);
}
