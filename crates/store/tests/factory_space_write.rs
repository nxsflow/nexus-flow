//! A factory space's history (RFC 0013, "Changing a rule: proposals, acceptance and history"): the
//! storage crate refuses every write to a `factoryChange` after its creation, and refuses a text
//! write in a factory space that does not write a `factoryChange` in the same transaction. A text
//! is a `factoryText`, a `factoryRole` or GENESIS.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::{self, init};
use nexus_flow_store::space_kind::SpaceKind;
use nexus_flow_store::write::{Write, WriteError};
use nexus_flow_store::write_once::Change;
use nocentraldb::{ObjectId, RichText, Value};

/// A factory space of the device's own, opened by id, in a scratch folder the caller removes.
fn factory_space(test: &str) -> (PathBuf, Opened, SpaceId) {
    let base = scratch(test);
    let data = data_dir(&base.join("data"));
    let space = block_on(space::create(&data, keys(&data), SpaceKind::Factory)).unwrap();
    let opened = block_on(opened::space(space, None, &data, keys(&data))).unwrap();
    assert_eq!(opened.kind(&space), Some(SpaceKind::Factory));
    (base, opened, space)
}

fn text(w: &mut Write<'_, '_>) -> Result<ObjectId, WriteError> {
    w.create(
        "factoryText",
        [
            ("part", Value::from("config")),
            ("body", RichText::from_markdown("# Config\n")),
            ("version", Value::from("0123456789abcdef")),
            ("createdAt", Value::from("2026-12-25T10:00:00Z")),
        ],
    )
}

fn role(w: &mut Write<'_, '_>) -> Result<ObjectId, WriteError> {
    w.create(
        "factoryRole",
        [
            ("name", Value::from("coder")),
            ("body", RichText::from_markdown("# Role: coder\n")),
            ("version", Value::from("0123456789abcdef")),
            ("createdAt", Value::from("2026-12-25T10:00:00Z")),
        ],
    )
}

fn genesis(w: &mut Write<'_, '_>) -> Result<ObjectId, WriteError> {
    w.create(
        "genesisText",
        [
            ("body", RichText::from_markdown("# GENESIS\n")),
            ("version", Value::from("0123456789abcdef")),
            ("createdAt", Value::from("2026-12-25T10:00:00Z")),
        ],
    )
}

fn change(w: &mut Write<'_, '_>, target: &str) -> Result<ObjectId, WriteError> {
    w.create(
        "factoryChange",
        [
            ("target", Value::from(target)),
            ("version", Value::from("0123456789abcdef")),
            ("diff", Value::from("")),
            ("why", Value::from("Because.")),
            ("source", Value::from("person")),
            ("by", Value::from("9b2d")),
            ("at", Value::from("2026-12-25T10:00:00Z")),
        ],
    )
}

fn assert_no_change_record(result: Result<nocentraldb::Written, WriteError>, what: &str) {
    let err = result.expect_err(&format!("{what} without a factoryChange must be refused"));
    assert!(
        matches!(err, WriteError::FactoryChange(_)),
        "{what}: {err:?}"
    );
}

#[test]
fn a_text_written_with_its_change_record_is_written() {
    let (base, opened, space) = factory_space("factory-text-with-change");

    for (what, write) in [
        ("factory text", text as fn(&mut Write<'_, '_>) -> _),
        ("role", role),
        ("GENESIS", genesis),
    ] {
        block_on(opened.write(&space, |w| {
            write(w)?;
            change(w, "config").map(drop)
        }))
        .unwrap_or_else(|e| panic!("{what} with its change: {e}"));
    }
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_text_created_without_a_change_record_is_refused_and_nothing_is_written() {
    let (base, opened, space) = factory_space("factory-text-alone");

    assert_no_change_record(
        block_on(opened.write(&space, |w| text(w).map(drop))),
        "a factory text",
    );
    assert_no_change_record(
        block_on(opened.write(&space, |w| role(w).map(drop))),
        "a role",
    );
    assert_no_change_record(
        block_on(opened.write(&space, |w| genesis(w).map(drop))),
        "GENESIS",
    );

    let held = block_on(opened.find(&space, "factoryText", "byPart", vec![Value::from("config")]))
        .unwrap();
    assert!(held.is_empty(), "the refused change wrote nothing");
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_text_changed_without_a_change_record_is_refused() {
    let (base, opened, space) = factory_space("factory-text-update");
    let mut id = None;
    block_on(opened.write(&space, |w| {
        id = Some(text(w)?);
        change(w, "config").map(drop)
    }))
    .unwrap();
    let id = id.unwrap();

    assert_no_change_record(
        block_on(opened.write(&space, |w| {
            w.update(
                "factoryText",
                id,
                [("version", Value::from("fedcba9876543210"))],
            )
        })),
        "a text's update",
    );
    assert_no_change_record(
        block_on(opened.write(&space, |w| w.delete("factoryText", id))),
        "a text's delete",
    );
    block_on(opened.write(&space, |w| {
        w.update(
            "factoryText",
            id,
            [("version", Value::from("fedcba9876543210"))],
        )?;
        change(w, "config").map(drop)
    }))
    .expect("an update with its change record is written");
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_change_record_takes_no_change_after_its_creation() {
    let (base, opened, space) = factory_space("factory-change-write-once");
    let mut id = None;
    block_on(opened.write(&space, |w| {
        text(w)?;
        id = Some(change(w, "config")?);
        Ok(())
    }))
    .unwrap();
    let id = id.unwrap();

    let set = block_on(opened.write(&space, |w| {
        w.update("factoryChange", id, [("why", Value::from("Other."))])
    }));
    let deleted = block_on(opened.write(&space, |w| w.delete("factoryChange", id)));
    for (result, want) in [(set, Change::Set), (deleted, Change::Delete)] {
        match result.unwrap_err() {
            WriteError::WriteOnce(e) => {
                assert_eq!(e.collection, "factoryChange");
                assert_eq!(e.change, want);
            }
            other => panic!("{other:?}"),
        }
    }
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn genesis_in_the_repository_space_is_written_without_a_change_record() {
    let base = scratch("factory-genesis-repository");
    let data = data_dir(&base.join("data"));
    let repo = base.join("repo");
    let space: SpaceId = block_on(init(&repo, &data, keys(&data)))
        .unwrap()
        .space
        .parse()
        .unwrap();
    let opened = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();

    block_on(opened.write(&space, |w| genesis(w).map(drop)))
        .expect("the copy in the repository space takes no change record");
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}
