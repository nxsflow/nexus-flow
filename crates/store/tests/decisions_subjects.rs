//! RFC 0003, "Reading decisions" (NXS-306): `subjects` lists every subject a decision has, first
//! those `tickets` names, in its order, then the rest by label. A moved v1 memory has `tickets`
//! "no ticket" and its references as subjects, so `show` lists them as `--ticket` finds them.

mod common;

use common::block_on;
use common::checkout::Checkout;
use nexus_flow_store::decisions::{self, DecisionFilter, DecisionKey};
use nexus_flow_store::opened::Opened;
use nocentraldb::Value;

/// Writes a decision with `tickets` as stored and one subject per label of `subjects`, in that
/// order, as the move writes one; returns its object id.
fn written(checkout: &Checkout, opened: &Opened, tickets: &str, subjects: &[&str]) -> String {
    let mut id = None;
    block_on(opened.write(&checkout.space, |w| {
        let decision = w.create(
            "decisionsDecision",
            [
                ("handle", Value::from("2025-03-04-no-ticket-auth")),
                ("date", Value::from("2025-03-04")),
                ("tickets", Value::from(tickets)),
                ("title", Value::from("Tokens expire after an hour.")),
                ("decidedBy", Value::from("ana")),
                ("why", Value::from("carried over from memory")),
                ("insteadOf", Value::from("carried over from memory")),
                ("body", Value::from("")),
                ("author", Value::from("someone")),
            ],
        )?;
        id = Some(decision);
        w.create(
            "decisionsTopic",
            [
                ("decision", Value::from(decision)),
                ("topic", Value::from("auth")),
                ("date", Value::from("2025-03-04")),
            ],
        )?;
        for label in subjects {
            w.create(
                "decisionsSubject",
                [
                    ("decision", Value::from(decision)),
                    ("label", Value::from(*label)),
                    ("date", Value::from("2025-03-04")),
                ],
            )?;
        }
        Ok(())
    }))
    .unwrap();
    id.unwrap().to_string()
}

fn labels(opened: &Opened, id: &str) -> Vec<String> {
    let shown = block_on(decisions::show(opened, &DecisionKey::from(id))).unwrap();
    shown.subjects.into_iter().map(|s| s.label).collect()
}

#[test]
fn a_moved_memory_lists_its_references_as_subjects_by_label_and_ticket_finds_it() {
    let checkout = Checkout::new("decisions-subjects-memory");
    let opened = checkout.opened();
    let id = written(
        &checkout,
        &opened,
        "no ticket",
        &["zz.9", "ab.gone", "NXS-7"],
    );

    assert_eq!(labels(&opened, &id), ["NXS-7", "ab.gone", "zz.9"]);

    let filter = DecisionFilter {
        ticket: Some("ab.gone".to_owned()),
        ..DecisionFilter::default()
    };
    let found = block_on(decisions::list_full(&opened, &filter)).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, id);
    assert_eq!(found[0].subjects.len(), 3);
}

#[test]
fn the_subjects_tickets_names_come_first_in_its_order_and_the_rest_by_label() {
    let checkout = Checkout::new("decisions-subjects-mixed");
    let opened = checkout.opened();
    let id = written(
        &checkout,
        &opened,
        "NXS-9, NXS-2",
        &["NXS-2", "zz.1", "NXS-9", "ab.1"],
    );

    assert_eq!(labels(&opened, &id), ["NXS-9", "NXS-2", "ab.1", "zz.1"]);
}
