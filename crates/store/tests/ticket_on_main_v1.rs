//! A moved ticket's `on_main` (RFC 0008, "How the ops are replayed"; RFC 0002, "Derived state"):
//! a done ticket with a `v1Id` is on main when a commit reachable from the base branch names its
//! key or its v1 id in its title. The v1 id counts only as a token standing alone, and never as
//! part of a range.

mod common;

use common::checkout::Checkout;
use nexus_flow_store::opened::Opened;
use nexus_flow_store::tickets::Ticket;

/// A ticket with `title`, closed as done, that the move brought from the v1 item `v1_id`.
fn moved(checkout: &Checkout, opened: &Opened, title: &str, v1_id: &str) -> Ticket {
    let ticket = checkout.done(opened, title);
    checkout.set(opened, &ticket.id, "v1Id", v1_id);
    ticket
}

fn on_main(checkout: &Checkout, opened: &Opened, ticket: &Ticket) -> Option<bool> {
    checkout.show(opened, &ticket.key).derived.on_main
}

#[test]
fn a_done_moved_ticket_is_on_main_once_a_base_commit_names_its_v1_id() {
    let checkout = Checkout::new("on-main-v1-id");
    let opened = checkout.opened();
    let named = moved(&checkout, &opened, "Named", "6j6v.pzkb");
    let unnamed = moved(&checkout, &opened, "Not named", "6j6v.qqqq");
    let elsewhere = moved(&checkout, &opened, "On a branch", "6j6v.rrrr");
    checkout.commit("6j6v.pzkb — fix the reader");
    checkout.git(&["checkout", "-q", "-b", "elsewhere"]);
    checkout.commit("6j6v.rrrr — not merged");
    checkout.git(&["checkout", "-q", "main"]);

    assert_eq!(on_main(&checkout, &opened, &named), Some(true));
    assert_eq!(on_main(&checkout, &opened, &unnamed), Some(false));
    assert_eq!(on_main(&checkout, &opened, &elsewhere), Some(false));
}

#[test]
fn a_moved_ticket_is_still_on_main_by_its_key() {
    let checkout = Checkout::new("on-main-v1-key");
    let opened = checkout.opened();
    let ticket = moved(&checkout, &opened, "By key", "6j6v.pzkb");
    checkout.commit(&format!("{}: named by its key", ticket.key));

    assert_eq!(on_main(&checkout, &opened, &ticket), Some(true));
}

#[test]
fn a_v1_id_is_named_only_as_a_token_standing_alone() {
    let checkout = Checkout::new("on-main-v1-token");
    let opened = checkout.opened();
    let ticket = moved(&checkout, &opened, "Alone", "6j6v.pzkb");
    checkout.commit("x6j6v.pzkb is no v1 id");
    checkout.commit("6j6v.pzkbx is none either");
    checkout.commit("a.6j6v.pzkb nor this");
    checkout.commit("6j6v.pzkb.x nor this");

    assert_eq!(on_main(&checkout, &opened, &ticket), Some(false));

    checkout.commit("Close (6j6v.pzkb).");
    assert_eq!(on_main(&checkout, &opened, &ticket), Some(true));
}

#[test]
fn a_ticket_that_is_not_done_is_not_on_main_by_its_v1_id() {
    let checkout = Checkout::new("on-main-v1-open");
    let opened = checkout.opened();
    let ticket = checkout.ticket(&opened, "Open");
    checkout.set(&opened, &ticket.id, "v1Id", "6j6v.pzkb");
    checkout.commit("6j6v.pzkb — named while open");

    assert_eq!(on_main(&checkout, &opened, &ticket), Some(false));
}
