//! The move of a space nobody else has seen, on the seam (RFC 0012, "When the device already holds
//! an account"; NXS-538): `Engine::device_own_with` says whether every space of the device's own
//! account is fresh, and `Engine::device_move_space_with` creates the repository space again in the
//! device's database as it is now and writes the new id into `nexus-flow.toml`.

mod common;

use std::fs;

use common::{block_on, options, scratch};
use nexus_flow_facade::{init_with, Engine, NewTicket, Own};

#[test]
fn a_device_without_a_database_is_fresh_and_reading_creates_none() {
    let base = scratch("space-move-none");
    let setup = options(&base.join("data"));

    let own = block_on(Engine::device_own_with(&base.join("repo"), setup.clone())).unwrap();

    assert_eq!(own, Own::Fresh);
    assert!(!setup.data.device().exists(), "reading created a database");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_space_only_init_wrote_is_fresh() {
    let base = scratch("space-move-fresh");
    let repo = base.join("repo");
    block_on(init_with(&repo, options(&base.join("data")))).unwrap();

    let own = block_on(Engine::device_own_with(&repo, options(&base.join("data")))).unwrap();

    assert_eq!(own, Own::Fresh);
    assert_eq!(own.as_str(), "fresh");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_space_with_a_ticket_is_kept() {
    let base = scratch("space-move-ticket");
    let repo = base.join("repo");
    block_on(init_with(&repo, options(&base.join("data")))).unwrap();
    let engine = block_on(Engine::open_with(&repo, options(&base.join("data")))).unwrap();
    block_on(engine.ticket_create(NewTicket {
        kind: "chore".to_owned(),
        title: "Written before the sign-in".to_owned(),
        description: "Only on this machine".to_owned(),
        ..NewTicket::default()
    }))
    .unwrap();
    drop(engine);

    let own = block_on(Engine::device_own_with(&repo, options(&base.join("data")))).unwrap();

    assert_eq!(own, Own::Kept);
    assert_eq!(own.as_str(), "kept");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_space_a_finished_sync_may_have_shown_a_relay_is_kept() {
    let base = scratch("space-move-synced");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init_with(&repo, setup.clone())).unwrap();
    fs::write(setup.data.settings(), "synced_at = 1\n").unwrap();

    let own = block_on(Engine::device_own_with(&repo, setup)).unwrap();

    assert_eq!(own, Own::Kept);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn the_moved_space_is_created_again_and_named_in_nexus_flow_toml() {
    let base = scratch("space-move-move");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    let old = block_on(init_with(&repo, setup.clone())).unwrap().space;
    let before = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();

    let moved = block_on(Engine::device_move_space_with(&repo, setup.clone())).unwrap();

    assert_eq!(moved.old, old);
    assert_ne!(moved.new, old);
    let after = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    assert_eq!(
        after,
        before.replace(&old, &moved.new),
        "only the id changed"
    );
    let engine = block_on(Engine::open_with(&repo, setup)).unwrap();
    let members = block_on(engine.members()).unwrap();
    assert_eq!(members.len(), 1, "{members:?}");
    assert_eq!(members[0].role.as_deref(), Some("owner"), "{members:?}");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn the_account_s_other_devices_get_their_records_in_the_moved_space() {
    let base = scratch("space-move-account");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init_with(&repo, setup.clone())).unwrap();
    let first = block_on(Engine::open_with(&repo, setup.clone())).unwrap();
    let requested = block_on(Engine::device_join_request_with(
        &repo,
        options(&base.join("new-data")),
    ))
    .unwrap();
    block_on(first.device_pair(&requested.invitation)).unwrap();
    drop(first);
    block_on(Engine::device_move_space_with(&repo, setup.clone())).unwrap();
    let engine = block_on(Engine::open_with(&repo, setup)).unwrap();
    let before = block_on(engine.members()).unwrap();
    assert!(
        before
            .iter()
            .any(|m| m.member == requested.member_id && m.role.is_none()),
        "the other device is in the moved space without a record: {before:?}"
    );

    let written = block_on(engine.device_write_account_records()).unwrap();

    assert_eq!(written, 1);
    let members = block_on(engine.members()).unwrap();
    let other = members
        .iter()
        .find(|m| m.member == requested.member_id)
        .expect("the other device is a member");
    assert_eq!(other.role.as_deref(), Some("owner"), "{members:?}");
    assert_eq!(block_on(engine.device_write_account_records()).unwrap(), 0);
    fs::remove_dir_all(&base).unwrap();
}
