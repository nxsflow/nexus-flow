//! NXS-181: the move folds v1's ops one at a time with v1's own reducers, and each op's
//! difference is what it changed in v1's views (RFC 0008, "How the ops are replayed", "The fold
//! decides, not the op").

use std::collections::BTreeSet;

use nexus_flow_core::model::EdgeKind;
use nexus_flow_core::store::Store;
use nexus_flow_migrate::replay::fold::{Fold, ItemState, Value};
use nexus_flow_migrate::v1_reader::V1Op;

/// The ops a v1 store wrote, as the reader hands them to the move.
fn ops(store: &Store) -> Vec<V1Op> {
    let mut ops: Vec<V1Op> = store
        .export()
        .into_iter()
        .map(|op| V1Op {
            op_id: op.op_id,
            lamport: op.lamport,
            site: op.site,
            domain: op.domain,
            target_kind: op.target_kind,
            target_id: op.target_id,
            field: op.field,
            op_type: op.op_type,
            value: op.value,
            author: Some(op.author),
            wall_clock: Some(op.wall_clock),
            key_id: op.key_id,
            sig: op.sig,
            provenance: "own".to_owned(),
        })
        .collect();
    ops.sort_by(|a, b| (a.lamport, a.site, &a.op_id).cmp(&(b.lamport, b.site, &b.op_id)));
    ops
}

fn store(site: i64) -> Store {
    let mut store = Store::open_in_memory(site);
    store.set_wall_clock("2026-01-01T00:00:00Z");
    store
}

fn text(s: &str) -> Option<Value> {
    Some(Value::Text(s.to_owned()))
}

#[test]
fn an_items_first_op_makes_it_and_each_op_says_what_it_changed() {
    let mut v1 = store(1);
    v1.create_item("ab.1", "bug", "Crash", "ana");
    v1.set_field("ab.1", "priority", Some("P1".to_owned()), "ana");
    let mut fold = Fold::new();
    let ops = ops(&v1);
    let first = fold.step(&ops[0]).unwrap();
    assert_eq!(first, ["ab.1"]);
    let state = fold.state("ab.1").unwrap();
    assert_eq!(state.field("type"), text("bug"));
    assert_eq!(state.field("title"), None);
    for op in &ops[1..] {
        fold.step(op).unwrap();
    }
    let state = fold.state("ab.1").unwrap();
    assert_eq!(state.field("title"), text("Crash"));
    assert_eq!(state.field("status"), text("open"));
    assert_eq!(state.field("priority"), Some(Value::Int(1)));
    assert!(!state.deleted);
}

#[test]
fn a_write_that_lost_to_a_concurrent_one_changes_nothing() {
    let mut a = store(1);
    a.create_item("ab.1", "bug", "Crash", "ana");
    let mut b = store(2);
    b.apply(&a.export());
    a.set_field("ab.1", "title", Some("From a".to_owned()), "ana");
    b.set_field("ab.1", "title", Some("From b".to_owned()), "ben");
    a.apply(&b.export());
    let ops = ops(&a);
    let mut fold = Fold::new();
    let mut states = Vec::new();
    for op in &ops {
        fold.step(op).unwrap();
        states.push(fold.state("ab.1"));
    }
    let last = states.len() - 1;
    // The two concurrent titles have the same Lamport number; the later in v1's order wins the
    // register, and the earlier is folded first, so each one changes the title in turn. The
    // final title is the one v1 shows.
    let v1_title = a.get_item("ab.1").unwrap().unwrap().title;
    assert_eq!(
        states[last].as_ref().unwrap().field("title"),
        v1_title.as_deref().map(|t| Value::Text(t.to_owned()))
    );
    // Folding the losing write again, as a replica that saw it late would, changes nothing.
    let loser = ops
        .iter()
        .find(|op| {
            op.field == "title" && op.value.as_deref() != v1_title.as_deref() && op.lamport > 1
        })
        .unwrap()
        .clone();
    let before = fold.state("ab.1");
    fold.step(&loser).unwrap();
    assert_eq!(fold.state("ab.1"), before);
}

#[test]
fn edges_and_labels_are_the_items_links_and_labels() {
    let mut v1 = store(1);
    v1.create_item("ab.1", "epic", "Epic", "ana");
    v1.create_item("ab.2", "bug", "Bug", "ana");
    v1.create_item("ab.3", "bug", "Other", "ana");
    v1.add_edge("ab.2", "ab.1", EdgeKind::Parent, "ana");
    v1.add_edge("ab.2", "ab.3", EdgeKind::Dep, "ana");
    v1.add_edge("ab.2", "ab.3", EdgeKind::Mentions, "ana");
    v1.add_label("ab.2", "rfc", "ana");
    v1.remove_edge("ab.2", "ab.3", EdgeKind::Mentions, "ana");
    let mut fold = Fold::new();
    for op in ops(&v1) {
        fold.step(&op).unwrap();
    }
    let state: ItemState = fold.state("ab.2").unwrap();
    assert_eq!(state.parent.as_deref(), Some("ab.1"));
    assert_eq!(state.depends_on, BTreeSet::from(["ab.3".to_owned()]));
    assert!(state.mentions.is_empty());
    assert_eq!(state.labels, BTreeSet::from(["rfc".to_owned()]));
}

#[test]
fn a_deleted_item_keeps_its_fields_and_is_deleted() {
    let mut v1 = store(1);
    v1.create_item("ab.1", "bug", "Crash", "ana");
    v1.delete_item("ab.1", "ana");
    let mut fold = Fold::new();
    for op in ops(&v1) {
        fold.step(&op).unwrap();
    }
    let state = fold.state("ab.1").unwrap();
    assert!(state.deleted);
    assert_eq!(state.field("title"), text("Crash"));
}

#[test]
fn an_op_that_is_not_flows_changes_no_item() {
    let mut fold = Fold::new();
    let op = V1Op {
        op_id: "m1".to_owned(),
        lamport: 1,
        site: 1,
        domain: "fact".to_owned(),
        target_kind: "fact".to_owned(),
        target_id: "f-1".to_owned(),
        field: "body".to_owned(),
        op_type: "set".to_owned(),
        value: Some("x".to_owned()),
        author: Some("ana".to_owned()),
        wall_clock: Some("2026-01-01T00:00:00Z".to_owned()),
        key_id: None,
        sig: None,
        provenance: "unsigned".to_owned(),
    };
    assert!(fold.step(&op).unwrap().is_empty());
}
