//! RFC 0012, "When a second copy of the project merges", "Nothing is lost if it stops": only the
//! merge writes a `spaceMerge` and its `spaceMergeRecord`s, through the store's write path for the
//! merge (`Opened::write_as_merge`); every other write that names either collection is refused
//! and writes nothing of its change. A record takes no write after the change that creates it, for
//! the merge too; a merge takes the writes of its state as it goes on.

mod common;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::init;
use nexus_flow_store::write::WriteError;
use nexus_flow_store::write_once::Change;
use nocentraldb::{ObjectId, Value};

/// A repository space, freshly made, open on the device's database.
fn repository(test: &str) -> (std::path::PathBuf, Opened, SpaceId) {
    let base = scratch(test);
    let data = data_dir(&base.join("data"));
    let report = block_on(init(&base.join("repo"), &data, keys(&data))).unwrap();
    let opened = block_on(opened::repository(&base.join("repo"), &data, keys(&data))).unwrap();
    (base, opened, report.space.parse().unwrap())
}

fn merge_fields() -> Vec<(&'static str, Value)> {
    vec![
        ("from", Value::from("old-space")),
        ("startedAt", Value::from("2026-12-22T21:00:00Z")),
        ("state", Value::from("copying")),
    ]
}

fn record(merge: ObjectId, ticket: ObjectId) -> Vec<(&'static str, Value)> {
    vec![
        ("merge", Value::from(merge)),
        ("collection", Value::from("ticketsTicket")),
        ("source", Value::from("old-ticket")),
        ("target", Value::from(ticket.to_string())),
    ]
}

/// A merge, a copied ticket and its record, written by the merge in one change.
fn merged(opened: &Opened, space: &SpaceId) -> (ObjectId, ObjectId, ObjectId) {
    let mut ids = None;
    block_on(opened.write_as_merge(space, |w| {
        let merge = w.create("spaceMerge", merge_fields())?;
        let ticket = w.create("ticketsTicket", [("key", Value::from("ab.1"))])?;
        let record = w.create("spaceMergeRecord", record(merge, ticket))?;
        ids = Some((merge, ticket, record));
        Ok(())
    }))
    .unwrap();
    ids.unwrap()
}

#[test]
fn the_merge_writes_a_merge_a_ticket_and_its_record_in_one_change() {
    let (base, opened, space) = repository("merge-write");
    let (merge, _, record) = merged(&opened, &space);

    let read = block_on(opened.get(&space, "spaceMerge", merge))
        .unwrap()
        .unwrap();
    assert_eq!(read.get::<&str>("state").unwrap(), Some("copying"));
    let read = block_on(opened.get(&space, "spaceMergeRecord", record))
        .unwrap()
        .unwrap();
    assert_eq!(read.get::<&str>("source").unwrap(), Some("old-ticket"));
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn another_write_of_a_merge_or_a_record_is_refused_and_writes_nothing() {
    let (base, opened, space) = repository("merge-write-refused");
    for collection in ["spaceMerge", "spaceMergeRecord"] {
        let refused = block_on(opened.write(&space, |w| {
            w.create("ticketsTicket", [("key", Value::from("ab.9"))])?;
            w.create(collection, [("state", Value::from("copying"))])?;
            Ok(())
        }));

        match refused {
            Err(WriteError::MergeOnly(e)) => assert_eq!(e.collection, collection),
            other => panic!("{collection}: {other:?}"),
        }
    }
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_record_takes_no_write_after_its_create_even_by_the_merge() {
    let (base, opened, space) = repository("merge-write-once");
    let (_, _, record) = merged(&opened, &space);

    let refused = block_on(opened.write_as_merge(&space, |w| {
        w.update(
            "spaceMergeRecord",
            record,
            [("target", Value::from("other"))],
        )
    }));

    match refused {
        Err(WriteError::WriteOnce(e)) => {
            assert_eq!(e.collection, "spaceMergeRecord");
            assert_eq!(e.change, Change::Set);
        }
        other => panic!("{other:?}"),
    }
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn the_merge_moves_its_state_on() {
    let (base, opened, space) = repository("merge-write-state");
    let (merge, _, _) = merged(&opened, &space);

    block_on(opened.write_as_merge(&space, |w| {
        w.update("spaceMerge", merge, [("state", Value::from("linking"))])
    }))
    .unwrap();

    let read = block_on(opened.get(&space, "spaceMerge", merge))
        .unwrap()
        .unwrap();
    assert_eq!(read.get::<&str>("state").unwrap(), Some("linking"));
    std::fs::remove_dir_all(&base).unwrap();
}
