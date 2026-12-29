//! The repository's side of its join to a coordination (RFC 0013, "The coordination join lives in
//! the spaces"): `nxs space create-coordination` and `join-coordination` write a
//! `spaceCoordination` record into the repository space together with the `requestsRepository`
//! record, and `leave-coordination` sets `left` on it. The repository's coordination is the newest
//! record whose `left` is unset.

mod common;

use std::fs;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::board::{self, BoardFilter};
use nexus_flow_store::opened;
use nexus_flow_store::requests;
use nexus_flow_store::space::init;
use nexus_flow_store::space_coordination;
use nocentraldb::Value;

#[test]
fn create_leave_and_join_keep_the_repositorys_side_of_the_join() {
    let base = scratch("space-coordination");
    let data = data_dir(&base.join("data"));
    let repo = base.join("repo");
    block_on(init(&repo, &data, keys(&data))).unwrap();
    let open = || block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
    assert_eq!(block_on(space_coordination::read(&open())).unwrap(), None);

    let created = block_on(requests::create(&mut open(), Some("alpha")))
        .unwrap()
        .coordination;
    assert_eq!(
        block_on(space_coordination::read(&open())).unwrap(),
        Some(created),
        "create-coordination writes the record"
    );

    block_on(requests::leave(&mut open())).unwrap();
    assert_eq!(
        block_on(space_coordination::read(&open())).unwrap(),
        None,
        "leave-coordination sets left"
    );

    block_on(requests::join(&mut open(), created, None)).unwrap();
    assert_eq!(
        block_on(space_coordination::read(&open())).unwrap(),
        Some(created),
        "join-coordination writes a new record"
    );
    fs::remove_dir_all(&base).unwrap();
}

/// NXS-643: with no coordination in `nexus-flow.toml`, a command opens the space the repository
/// space's record names; a record whose space the database does not hold is refused as not held
/// yet, not as a file that names no coordination (RFC 0013, "The coordination join lives in the
/// spaces").
#[test]
fn a_record_whose_space_the_database_does_not_hold_is_refused_as_not_held() {
    let base = scratch("space-coordination-not-held");
    let data = data_dir(&base.join("data"));
    let repo = base.join("repo");
    block_on(init(&repo, &data, keys(&data))).unwrap();
    let elsewhere = data_dir(&base.join("elsewhere"));
    let unheld = block_on(nexus_flow_store::testing::create_space(
        &elsewhere,
        keys(&elsewhere),
    ));
    let opened = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
    let repository = opened
        .named_as(nexus_flow_store::space_kind::SpaceKind::Repository)
        .unwrap();
    let author = nexus_flow_store::members::member_id(&opened);
    block_on(opened.write(&repository, |w| {
        w.create(
            space_coordination::COLLECTION,
            [
                ("space", Value::from(unheld.to_string().as_str())),
                ("author", Value::from(author.as_str())),
                ("at", Value::from("2026-12-29T00:00:00Z")),
            ],
        )
        .map(drop)
    }))
    .unwrap();
    drop(opened);

    let opened = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
    let err = block_on(board::list(&opened, None, &BoardFilter::default())).unwrap_err();

    assert!(
        err.to_string()
            .contains(&format!("holds none of the coordination space {unheld}")),
        "{err}"
    );
    fs::remove_dir_all(&base).unwrap();
}
