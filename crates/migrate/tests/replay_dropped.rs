//! NXS-182: what the model has no field for, the move keeps only in the op's migration record,
//! with the outcome `dropped`: custom fields and list fields, chunks and thread links. The report
//! lists every ticket that held a custom field or a list field, with the field and its last value
//! (RFC 0008, "Workspaces the move refuses", "What the move reports"; NXS-319).

mod replay_run;

use nexus_flow_core::model::{LinkRelation, LinkWeight, MergeStrategy};
use nexus_flow_core::store::Store;
use nexus_flow_migrate::replay::dropped::{DroppedField, DroppedValue};
use nexus_flow_store::migration::replay::{self, Outcome};
use replay_run::{base64url, block_on, holds, run, v1_ops};

#[test]
fn custom_fields_list_fields_chunks_and_thread_links_are_kept_only_in_their_records() {
    let mut v1 = Store::open_in_memory(1);
    v1.set_wall_clock("2025-02-01T00:00:00Z");
    v1.create_item("s1.a", "bug", "Crash on start", "ana");
    let before: Vec<String> = v1.export().into_iter().map(|op| op.op_id).collect();
    v1.set_custom_field_merge(
        "s1.a",
        "severity",
        Some("high".into()),
        "ana",
        MergeStrategy::Lww,
    );
    v1.add_field_entry("s1.a", "links", "https://example.org/run/7", None, "ana");
    v1.append_chunk("s1.a", "transcript", "opaque chunk", "ana");
    v1.add_thread_link(
        "t-1",
        "s1.a",
        LinkRelation::Cited,
        LinkWeight::Passing,
        "ana",
    );
    v1.remove_thread_link("t-1", "s1.a", "ana");
    let exported = v1.export();
    let dropped: Vec<_> = exported
        .iter()
        .filter(|op| !before.contains(&op.op_id))
        .collect();
    assert_eq!(dropped.len(), 5);
    let ops = v1_ops(exported.clone());

    let moved = run("dropped", &ops);

    let records = block_on(replay::records(&moved.opened, &moved.run)).unwrap();
    for op in &dropped {
        assert_eq!(
            moved.outcome(&op.op_id),
            Some(Outcome::Dropped),
            "{} {}",
            op.target_kind,
            op.op_type
        );
        let record = records.iter().find(|r| r.origin == op.op_id).unwrap();
        assert_eq!(record.outcome, Outcome::Dropped);
        assert_eq!(record.item, "s1.a");
        assert!(
            holds(&moved.data, base64url(&op.canonical_bytes()).as_bytes()),
            "a dropped op's record keeps its payload"
        );
    }
}

#[test]
fn the_report_lists_each_ticket_that_held_a_custom_field_with_the_field_and_its_last_value() {
    let mut v1 = Store::open_in_memory(1);
    v1.set_wall_clock("2025-02-01T00:00:00Z");
    v1.create_item("s1.a", "bug", "Crash on start", "ana");
    v1.create_item("s1.b", "bug", "Slow search", "ana");
    v1.create_item("s1.c", "bug", "No custom field", "ana");
    let lww = MergeStrategy::Lww;
    v1.set_custom_field_merge("s1.a", "severity", Some("high".into()), "ana", lww);
    v1.set_custom_field_merge("s1.a", "severity", Some("critical".into()), "ben", lww);
    v1.set_custom_field_merge("s1.a", "area", Some("loader".into()), "ana", lww);
    v1.set_custom_field_merge("s1.b", "severity", Some("low".into()), "ana", lww);
    v1.set_custom_field_merge("s1.b", "severity", None, "ben", lww);
    v1.set_custom_field_merge("s9.z", "severity", Some("high".into()), "ana", lww);
    let ops = v1_ops(v1.export());

    let moved = run("dropped-report", &ops);

    let tickets = block_on(replay::moved(&moved.opened, moved.replay.tickets())).unwrap();
    let key = |id: &str| tickets[id].key.clone();
    let field = |ticket: String, field: &str, value: &str| DroppedField {
        ticket,
        what: "custom_field",
        field: field.to_owned(),
        value: DroppedValue::Text(value.to_owned()),
    };
    let mut expected = vec![
        field(key("s1.a"), "area", "loader"),
        field(key("s1.a"), "severity", "critical"),
        field(key("s1.b"), "severity", ""),
        field("s9.z".to_owned(), "severity", "high"),
    ];
    expected.sort_by(|a, b| (&a.ticket, &a.field).cmp(&(&b.ticket, &b.field)));
    assert_eq!(
        block_on(moved.replay.dropped(&moved.opened)).unwrap(),
        expected
    );
}

#[test]
fn the_report_lists_each_ticket_that_held_a_list_field_with_the_field_and_its_last_list_value() {
    let mut v1 = Store::open_in_memory(1);
    v1.set_wall_clock("2025-02-01T00:00:00Z");
    v1.create_item("s1.a", "bug", "Crash on start", "ana");
    v1.create_item("s1.b", "bug", "Slow search", "ana");
    v1.create_item("s1.c", "bug", "No list field", "ana");
    v1.add_field_entry("s1.a", "links", "https://example.org/run/7", None, "ana");
    v1.add_field_entry(
        "s1.a",
        "links",
        "https://example.org/run/9",
        Some("rerun"),
        "ben",
    );
    v1.add_field_entry("s1.a", "links", "https://example.org/run/8", None, "ana");
    v1.remove_field_entry("s1.a", "links", "https://example.org/run/8", "ben");
    v1.set_custom_field_merge(
        "s1.a",
        "links",
        Some("see runs".into()),
        "ana",
        MergeStrategy::Lww,
    );
    v1.add_field_entry("s1.b", "owners", "ana", None, "ana");
    v1.clear_field_entries("s1.b", "owners", "ben");
    v1.add_field_entry("s9.z", "links", "https://example.org/run/1", None, "ana");
    let ops = v1_ops(v1.export());

    let moved = run("dropped-list-report", &ops);

    let tickets = block_on(replay::moved(&moved.opened, moved.replay.tickets())).unwrap();
    let key = |id: &str| tickets[id].key.clone();
    let list = |ticket: String, field: &str, values: &[&str]| DroppedField {
        ticket,
        what: "list_field",
        field: field.to_owned(),
        value: DroppedValue::List(values.iter().map(|v| (*v).to_owned()).collect()),
    };
    let mut expected = vec![
        DroppedField {
            ticket: key("s1.a"),
            what: "custom_field",
            field: "links".to_owned(),
            value: DroppedValue::Text("see runs".to_owned()),
        },
        list(
            key("s1.a"),
            "links",
            &["https://example.org/run/7", "https://example.org/run/9"],
        ),
        list(key("s1.b"), "owners", &[]),
        list("s9.z".to_owned(), "links", &["https://example.org/run/1"]),
    ];
    expected.sort_by(|a, b| (&a.ticket, a.what, &a.field).cmp(&(&b.ticket, b.what, &b.field)));
    assert_eq!(
        block_on(moved.replay.dropped(&moved.opened)).unwrap(),
        expected
    );
}
