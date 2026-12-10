//! A ticket's `dependents` (RFC 0002, "Indexes", "Commands, JSON and the seam"): the tickets whose
//! `dependsOn` names it, each as `{key, status, done, on_main}`, in key order. No index can find
//! them, since NoCentralDB indexes no field of many links (R14), so `show` walks the space's
//! tickets, closed ones included; a deleted ticket is no dependent.

mod common;

use common::checkout::Checkout;

#[test]
fn show_lists_every_ticket_that_depends_on_it_in_key_order() {
    let checkout = Checkout::new("dependents");
    let opened = checkout.opened();
    let base = checkout.ticket(&opened, "Depended on");
    let unrelated = checkout.ticket(&opened, "Unrelated");
    let open = checkout.dependent(&opened, "Open", &[&base, &unrelated]);
    let merged = checkout.dependent(&opened, "Merged", &[&base]);
    checkout.close(&opened, &merged.id, "done");
    checkout.commit(&format!("{}: merged", merged.key));
    let started = checkout.dependent(&opened, "In progress", &[&base]);
    checkout.set(&opened, &started.id, "status", "in_progress");
    let deleted = checkout.dependent(&opened, "Deleted", &[&base]);
    checkout.delete(&opened, &deleted.id);
    let _elsewhere = checkout.dependent(&opened, "Waits for another", &[&unrelated]);

    let dependents: Vec<(String, String, Option<bool>, Option<bool>)> = checkout
        .show(&opened, &base.key)
        .dependents
        .into_iter()
        .map(|e| (e.key, e.status, e.done, e.on_main))
        .collect();

    let edge = |key: &str, status: &str, done, on_main| {
        (key.to_owned(), status.to_owned(), Some(done), Some(on_main))
    };
    assert_eq!(
        dependents,
        [
            edge(&open.key, "open", false, false),
            edge(&merged.key, "closed", true, true),
            edge(&started.key, "in_progress", false, false),
        ]
    );
    assert!(checkout.show(&opened, &open.key).dependents.is_empty());
}
