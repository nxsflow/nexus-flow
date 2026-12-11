//! The genesis module's collection (RFC 0004, "GENESIS in the repository space"): one
//! `genesisText` object per repository space, its body rich text whose vocabulary declares the
//! mark's node, its other fields strings, and `byCreatedAt`, the index that finds the space's
//! GENESIS: the object created first, ties broken by the smaller object id.

mod common;

use common::block_on;
use nexus_flow_store::model;
use nocentraldb::{Db, ObjectId, OpenOptions, RichText, Space, Value};

fn open() -> (Db, Space) {
    let db = block_on(Db::open(OpenOptions::new(model::LOCK).in_memory())).unwrap();
    let space = block_on(db.spaces().create()).unwrap();
    (db, space)
}

fn create(space: &Space, created_at: &str, markdown: &str) -> ObjectId {
    block_on(space.create(
        "genesisText",
        vec![
            ("body", RichText::from_markdown(markdown)),
            ("commit", Value::from("0f3c")),
            ("committedAt", Value::from("2026-12-11T09:40:02Z")),
            ("subject", Value::from("NXS-426: GENESIS (#452)")),
            ("base", Value::from("main")),
            ("copiedAt", Value::from("2026-12-11T09:41:10Z")),
            ("author", Value::from("9b2d")),
            ("createdAt", Value::from(created_at)),
        ],
    ))
    .unwrap_or_else(|e| panic!("genesisText is a collection of the model: {e}"))
    .ids[0]
}

#[test]
fn a_genesis_text_holds_its_body_as_rich_text_and_its_fields() {
    let (_db, space) = open();
    let id = create(
        &space,
        "2026-12-11T09:41:10Z",
        "# GENESIS\n\nWe build **nxs**.",
    );
    let read = block_on(space.get("genesisText", id)).unwrap().unwrap();
    let body: RichText = read.get("body").unwrap().expect("the body is written");
    assert_eq!(body.markdown(), "# GENESIS\n\nWe build **nxs**.");
    for (field, want) in [
        ("commit", "0f3c"),
        ("committedAt", "2026-12-11T09:40:02Z"),
        ("subject", "NXS-426: GENESIS (#452)"),
        ("base", "main"),
        ("copiedAt", "2026-12-11T09:41:10Z"),
        ("author", "9b2d"),
        ("createdAt", "2026-12-11T09:41:10Z"),
    ] {
        assert_eq!(read.get::<&str>(field).unwrap(), Some(want), "{field}");
    }
}

#[test]
fn by_created_at_finds_the_object_created_first() {
    let (db, space) = open();
    let later = create(&space, "2026-12-11T10:00:00Z", "Later");
    let first = create(&space, "2026-12-11T09:00:00Z", "First");
    let query = db
        .index("genesisText", "byCreatedAt")
        .expect("genesisText.byCreatedAt is declared");
    let page = block_on(space.find(query)).expect("byCreatedAt runs in one space");
    let ids: Vec<ObjectId> = page.items.iter().map(|o| o.id()).collect();
    assert_eq!(ids, vec![first, later]);
}
