//! A space finds its factory space through one `spaceFactory` record (RFC 0013, "The factory
//! space", **Finding it.**): it is read as `spaceOrigin` is, the object created first winning and
//! ties broken by the smaller object id, and the store refuses every write of it through
//! `Opened::write`.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::config::Config;
use nexus_flow_store::factory::record;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space;
use nexus_flow_store::space_kind::SpaceKind;
use nexus_flow_store::testing::factory::write_record;
use nexus_flow_store::write::WriteError;
use nocentraldb::Value;

/// A repository space without a factory space, as one created before factory spaces existed,
/// opened in its checkout, and two factory spaces' ids.
fn repository(test: &str) -> (PathBuf, Opened, SpaceId, [SpaceId; 2]) {
    let base = scratch(test);
    let data = data_dir(&base.join("data"));
    let repo = base.join("repo");
    let space = block_on(space::create(&data, keys(&data), SpaceKind::Repository)).unwrap();
    Config::new(&space.to_string()).write_new(&repo).unwrap();
    let factories =
        [(); 2].map(|()| block_on(space::create(&data, keys(&data), SpaceKind::Factory)).unwrap());
    let opened = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
    (base, opened, space, factories)
}

#[test]
fn a_space_without_a_record_has_no_factory_space() {
    let (base, opened, _, _) = repository("factory-record-none");
    assert_eq!(block_on(record::read(&opened)).unwrap(), None);
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn the_record_created_first_names_the_factory_space() {
    let (base, opened, space, [first, second]) = repository("factory-record-first");
    block_on(write_record(
        &opened,
        &space,
        &second.to_string(),
        "2026-12-25T10:00:01Z",
    ));
    block_on(write_record(
        &opened,
        &space,
        &first.to_string(),
        "2026-12-25T10:00:00Z",
    ));
    assert_eq!(block_on(record::read(&opened)).unwrap(), Some(first));
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn of_two_records_created_at_once_the_smaller_object_id_wins() {
    let (base, opened, space, [one, other]) = repository("factory-record-tie");
    let at = "2026-12-25T10:00:00Z";
    let a = block_on(write_record(&opened, &space, &one.to_string(), at));
    let b = block_on(write_record(&opened, &space, &other.to_string(), at));
    let want = if a.to_string() < b.to_string() {
        one
    } else {
        other
    };
    assert_eq!(block_on(record::read(&opened)).unwrap(), Some(want));
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_write_of_the_record_through_the_write_path_is_refused() {
    let (base, opened, space, [factory, other]) = repository("factory-record-write");
    let id = block_on(write_record(
        &opened,
        &space,
        &factory.to_string(),
        "2026-12-25T10:00:00Z",
    ));

    let created = block_on(opened.write(&space, |w| {
        w.create(
            "spaceFactory",
            [
                ("space", Value::from(other.to_string().as_str())),
                ("createdAt", Value::from("2000-01-01T00:00:00Z")),
            ],
        )
        .map(drop)
    }));
    let set = block_on(opened.write(&space, |w| {
        w.update(
            "spaceFactory",
            id,
            [("space", Value::from(other.to_string().as_str()))],
        )
    }));
    let deleted = block_on(opened.write(&space, |w| w.delete("spaceFactory", id)));

    for result in [created, set, deleted] {
        let err = result.unwrap_err();
        assert!(matches!(err, WriteError::FactoryRecord(_)), "{err:?}");
    }
    assert_eq!(block_on(record::read(&opened)).unwrap(), Some(factory));
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}
