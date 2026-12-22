//! The frame's collection for the repository's origin (RFC 0012, "The repository's origin in the
//! space", "Where it is stored"): one `spaceOrigin` object per repository space, its fields
//! strings, and `byCreatedAt`, the index that finds the space's origin.

mod common;

use common::block_on;
use nexus_flow_store::model;
use nocentraldb::{Db, OpenOptions, Value};

#[test]
fn a_space_origin_holds_host_org_repo_author_and_created_at() {
    let db = block_on(Db::open(OpenOptions::new(model::LOCK).in_memory())).unwrap();
    let space = block_on(db.spaces().create()).unwrap();
    let fields = [
        ("host", "github.com"),
        ("org", "nxsflow"),
        ("repo", "nexus-flow"),
        ("author", "9b2d"),
        ("createdAt", "2026-12-22T09:41:10Z"),
    ];
    let id = block_on(
        space.create(
            "spaceOrigin",
            fields
                .iter()
                .map(|(k, v)| (*k, Value::from(*v)))
                .collect::<Vec<_>>(),
        ),
    )
    .unwrap_or_else(|e| panic!("spaceOrigin is a collection of the model: {e}"))
    .ids[0];
    let read = block_on(space.get("spaceOrigin", id)).unwrap().unwrap();
    for (field, want) in fields {
        assert_eq!(read.get::<&str>(field).unwrap(), Some(want), "{field}");
    }
    let found = block_on(space.find(db.index("spaceOrigin", "byCreatedAt").unwrap())).unwrap();
    assert_eq!(found.items.len(), 1);
}
