//! The factory module's collections and the frame's two new ones (RFC 0013, "The factory space",
//! "The factory texts", "Changing a rule", "How a role session reads its rules" and "The
//! coordination join lives in the spaces"): each holds the fields the RFC names, with the indexes
//! that find a part, a role, a proposal, a part's changes, a target's copies, a space's factory
//! space and its coordination; every role and every change of a factory space is listed whole as
//! well; the kind marker names `factory`; and GENESIS gains `version`.

mod common;

use common::block_on;
use nexus_flow_store::model;
use nocentraldb::{Db, OpenOptions, RichText, Space, Value};

fn db() -> (Db, Space) {
    let db = block_on(Db::open(OpenOptions::new(model::LOCK).in_memory())).unwrap();
    let space = block_on(db.spaces().create()).unwrap();
    (db, space)
}

/// Creates an object of `collection` with the string fields `strings` and the extra `values`,
/// reads it back, checks the strings, and checks that `index` finds it, its equality prefix fixed
/// to `equal`.
fn holds(
    collection: &str,
    strings: &[(&str, &str)],
    values: Vec<(&str, Value)>,
    index: &str,
    equal: &[&str],
) {
    let (db, space) = db();
    let mut fields: Vec<(&str, Value)> =
        strings.iter().map(|(k, v)| (*k, Value::from(*v))).collect();
    fields.extend(values);
    let id = block_on(space.create(collection, fields))
        .unwrap_or_else(|e| panic!("{collection} is a collection of the model: {e}"))
        .ids[0];
    let read = block_on(space.get(collection, id)).unwrap().unwrap();
    for (field, want) in strings {
        assert_eq!(
            read.get::<&str>(field).unwrap(),
            Some(*want),
            "{collection}.{field}"
        );
    }
    let equal: Vec<Value> = equal.iter().map(|v| Value::from(*v)).collect();
    let query = db.index(collection, index).unwrap().equal(equal);
    let found = block_on(space.find(query)).unwrap();
    assert_eq!(found.items.len(), 1, "{collection}.{index}");
}

#[test]
fn a_factory_text_holds_its_part_body_version_and_created_at() {
    for part in [
        "factory",
        "config",
        "status-note",
        "merge-gate-rules",
        "merge-gate-prompt",
        "merge-gate-schema",
    ] {
        holds(
            "factoryText",
            &[
                ("part", part),
                ("version", "0123456789abcdef"),
                ("createdAt", "2026-12-25T10:00:00Z"),
            ],
            vec![("body", RichText::from_markdown("# Factory\n"))],
            "byPart",
            &[part],
        );
    }
}

#[test]
fn a_factory_role_holds_its_name_body_prime_retired_version_and_created_at() {
    holds(
        "factoryRole",
        &[
            ("name", "coder"),
            ("prime", "factory: full\n"),
            ("version", "0123456789abcdef"),
            ("createdAt", "2026-12-25T10:00:00Z"),
        ],
        vec![
            ("body", RichText::from_markdown("# Role: coder\n")),
            ("retired", Value::from(false)),
        ],
        "byName",
        &["coder"],
    );
}

#[test]
fn a_factory_proposal_holds_the_fields_of_the_rfc() {
    for status in ["open", "accepted", "declined", "withdrawn"] {
        holds(
            "factoryProposal",
            &[
                ("key", "ka.1"),
                ("target", "role:coder"),
                ("baseVersion", "0123456789abcdef"),
                ("body", "# Role: coder\n"),
                ("why", "Because."),
                ("status", status),
                ("statusAt", "2026-12-25T10:00:00Z"),
                ("statusBy", "9b2d"),
                ("statusComment", "Fine."),
                ("createdAt", "2026-12-25T10:00:00Z"),
                ("createdBy", "9b2d"),
            ],
            Vec::new(),
            "byKey",
            &["ka.1"],
        );
    }
}

#[test]
fn a_factory_change_holds_the_fields_of_the_rfc() {
    for source in ["person", "shipped-default", "import"] {
        holds(
            "factoryChange",
            &[
                ("target", "config"),
                ("previous", "0123456789abcdef"),
                ("version", "fedcba9876543210"),
                ("diff", "@@ -1 +1 @@\n-a\n+b\n"),
                ("why", "Because."),
                ("source", source),
                ("by", "9b2d"),
                ("at", "2026-12-25T10:00:00Z"),
            ],
            Vec::new(),
            "byTarget",
            &["config"],
        );
    }
}

#[test]
fn a_factory_copy_holds_the_fields_of_the_rfc() {
    holds(
        "factoryCopy",
        &[
            ("target", "role:coder"),
            ("source", "a factory space"),
            ("version", "0123456789abcdef"),
            ("body", "# Role: coder\n"),
            ("copiedAt", "2026-12-25T10:00:00Z"),
        ],
        Vec::new(),
        "byTarget",
        &["role:coder"],
    );
}

#[test]
fn a_space_factory_record_holds_the_space_author_and_created_at() {
    holds(
        "spaceFactory",
        &[
            ("space", "a factory space"),
            ("author", "9b2d"),
            ("createdAt", "2026-12-25T10:00:00Z"),
        ],
        Vec::new(),
        "byCreatedAt",
        &[],
    );
}

#[test]
fn a_space_coordination_record_holds_the_space_left_author_and_at() {
    holds(
        "spaceCoordination",
        &[
            ("space", "a coordination space"),
            ("author", "9b2d"),
            ("at", "2026-12-25T10:00:00Z"),
        ],
        vec![("left", Value::from(true))],
        "byAt",
        &[],
    );
}

#[test]
fn the_kind_marker_names_a_factory_space() {
    holds(
        "spaceKind",
        &[("kind", "factory")],
        Vec::new(),
        "byKind",
        &[],
    );
}

#[test]
fn genesis_holds_a_version() {
    holds(
        "genesisText",
        &[
            ("version", "0123456789abcdef"),
            ("createdAt", "2026-12-25T10:00:00Z"),
        ],
        Vec::new(),
        "byCreatedAt",
        &[],
    );
}

#[test]
fn every_role_and_every_change_of_a_factory_space_is_listed_without_its_name() {
    holds(
        "factoryRole",
        &[
            ("name", "coder"),
            ("version", "0123456789abcdef"),
            ("createdAt", "2026-12-25T10:00:00Z"),
        ],
        vec![("body", RichText::from_markdown("# Role: coder\n"))],
        "byCreatedAt",
        &[],
    );
    holds(
        "factoryChange",
        &[
            ("target", "role:coder"),
            ("version", "0123456789abcdef"),
            ("diff", ""),
            ("why", "Because."),
            ("source", "person"),
            ("by", "9b2d"),
            ("at", "2026-12-25T10:00:00Z"),
        ],
        Vec::new(),
        "byAt",
        &[],
    );
}

#[test]
fn the_proposals_of_a_space_are_listed_by_status_and_all_together() {
    for (index, equal) in [("byStatus", &["open"][..]), ("byCreatedAt", &[][..])] {
        holds(
            "factoryProposal",
            &[
                ("key", "ka.1"),
                ("target", "config"),
                ("baseVersion", "0123456789abcdef"),
                ("body", "# Config\n"),
                ("why", "Because."),
                ("status", "open"),
                ("createdAt", "2026-12-25T10:00:00Z"),
                ("createdBy", "9b2d"),
            ],
            Vec::new(),
            index,
            equal,
        );
    }
}
