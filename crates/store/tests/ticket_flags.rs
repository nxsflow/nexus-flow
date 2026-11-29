//! The flag `pr_closed_unmerged` (RFC 0002, "Derived state", "Work links"): a PR linked to the
//! ticket was closed without merge after the ticket's last close. A PR's state is recorded, not
//! fetched, and a work link keeps no time of its recording but its `createdAt`, so a closed PR
//! counts as closed after the last close when the ticket is not closed, or when it was linked
//! after the ticket's `closedAt`.

mod common;

use common::checkout::{branch, pr, Checkout};
use nexus_flow_store::opened::Opened;
use nexus_flow_store::tickets::{NewWork, Ticket};

const URL: &str = "https://github.com/nxsflow/nexus-flow/pull/12";

fn closed(url: &str) -> NewWork {
    NewWork {
        state: Some("closed".to_owned()),
        ..pr(url)
    }
}

fn flags(checkout: &Checkout, opened: &Opened, ticket: &Ticket) -> Vec<String> {
    checkout.show(opened, &ticket.key).derived.flags
}

/// Closes the ticket `ticket` as done at `at`.
fn close_at(checkout: &Checkout, opened: &Opened, ticket: &Ticket, at: &str) {
    checkout.close(opened, &ticket.id, "done");
    checkout.set(opened, &ticket.id, "closedAt", at);
}

#[test]
fn a_ticket_reopened_by_a_pr_closed_without_merge_carries_pr_closed_unmerged() {
    let checkout = Checkout::new("flags-pr-reopened");
    let opened = checkout.opened();
    let ticket = checkout.ticket(&opened, "Its PR was closed");
    checkout.link(&opened, &ticket.key, pr(URL));
    checkout.close(&opened, &ticket.id, "done");
    assert!(
        flags(&checkout, &opened, &ticket).is_empty(),
        "the PR is open"
    );

    let reopened = checkout.link(&opened, &ticket.key, closed(URL));

    assert_eq!(reopened.status, "open");
    assert_eq!(reopened.derived.flags, ["pr_closed_unmerged"]);
}

#[test]
fn an_open_ticket_whose_pr_was_closed_without_merge_carries_pr_closed_unmerged() {
    let checkout = Checkout::new("flags-pr-open");
    let opened = checkout.opened();
    let ticket = checkout.ticket(&opened, "Never closed");
    checkout.link(&opened, &ticket.key, pr(URL));
    let merged = checkout.ticket(&opened, "Merged");
    checkout.link(
        &opened,
        &merged.key,
        NewWork {
            state: Some("merged".to_owned()),
            ..pr(URL)
        },
    );

    checkout.link(&opened, &ticket.key, closed(URL));

    assert_eq!(flags(&checkout, &opened, &ticket), ["pr_closed_unmerged"]);
    assert!(flags(&checkout, &opened, &merged).is_empty());
}

#[test]
fn a_close_after_the_pr_was_linked_clears_the_flag_and_a_pr_linked_closed_later_sets_it() {
    let checkout = Checkout::new("flags-pr-close-again");
    let opened = checkout.opened();
    let ticket = checkout.ticket(&opened, "Closed again");
    checkout.link(&opened, &ticket.key, closed(URL));
    checkout.link(&opened, &ticket.key, branch("the-fix"));
    close_at(&checkout, &opened, &ticket, "2999-01-01T00:00:00Z");
    assert!(
        flags(&checkout, &opened, &ticket).is_empty(),
        "the ticket was closed after its PR was linked"
    );

    let linked_later = checkout.ticket(&opened, "PR linked after the close");
    checkout.link(&opened, &linked_later.key, branch("the-fix"));
    close_at(&checkout, &opened, &linked_later, "2000-01-01T00:00:00Z");
    let still_done = checkout.link(&opened, &linked_later.key, closed(URL));

    assert_eq!(still_done.status, "closed", "the branch still holds it");
    assert_eq!(still_done.derived.flags, ["pr_closed_unmerged"]);
}
