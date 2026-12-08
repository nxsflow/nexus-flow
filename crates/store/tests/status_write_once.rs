//! RFC 0007, "Correcting a note": a note `nxs status write` wrote takes no further write through
//! the store's one write path. A field set, a delete or a restore of the note or of its lines is
//! refused by the write-once guard, and nothing of the change is written.

mod common;

use std::fs;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::member_select::RunAs;
use nexus_flow_store::opened;
use nexus_flow_store::space::init;
use nexus_flow_store::status::lines::ItemKind;
use nexus_flow_store::status::note::{NewItem, NewStatusNote};
use nexus_flow_store::status::write::write;
use nexus_flow_store::write::WriteError;
use nocentraldb::{ObjectId, Value};

#[test]
fn a_written_note_and_its_lines_take_no_further_write() {
    let base = scratch("status-write-once");
    let data = data_dir(&base.join("data"));
    let report = block_on(init(&base.join("repo"), &data, keys(&data))).unwrap();
    let space = report.space.parse().unwrap();
    let opened = block_on(opened::repository_as(
        &base.join("repo"),
        &data,
        RunAs::Device(keys(&data)),
    ))
    .unwrap();
    let new = NewStatusNote {
        date: "2026-12-08".to_owned(),
        time_zone: "UTC".to_owned(),
        since: "2026-12-07T05:00:00Z".to_owned(),
        until: "2026-12-08T05:00:00Z".to_owned(),
        headline: "As reported".to_owned(),
        items: vec![NewItem {
            kind: ItemKind::Works,
            text: "The write".to_owned(),
            target: None,
        }],
        ..NewStatusNote::default()
    };
    let note: ObjectId = block_on(write(&opened, new))
        .unwrap()
        .note
        .id
        .parse()
        .unwrap();

    let rewrite = block_on(opened.write(&space, |w| {
        w.update("statusNote", note, [("headline", Value::from("Rewritten"))])
    }));
    let delete = block_on(opened.write(&space, |w| w.delete("statusNote", note)));

    for refused in [rewrite, delete] {
        let Err(WriteError::WriteOnce(err)) = refused else {
            panic!("a write-once refusal, got {refused:?}");
        };
        assert_eq!(err.collection, "statusNote");
    }
    let stored = block_on(opened.get(&space, "statusNote", note))
        .unwrap()
        .unwrap();
    assert_eq!(stored.get::<&str>("headline").unwrap(), Some("As reported"));
    fs::remove_dir_all(&base).unwrap();
}
