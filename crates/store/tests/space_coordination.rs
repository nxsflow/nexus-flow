//! The repository's side of its join to a coordination (RFC 0013, "The coordination join lives in
//! the spaces"): `nxs space create-coordination` and `join-coordination` write a
//! `spaceCoordination` record into the repository space together with the `requestsRepository`
//! record, and `leave-coordination` sets `left` on it. The repository's coordination is the newest
//! record whose `left` is unset.

mod common;

use std::fs;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::opened;
use nexus_flow_store::requests;
use nexus_flow_store::space::init;
use nexus_flow_store::space_coordination;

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
