//! A role session's ad-hoc space (RFC 0001, "Roles in a space", "The role record", "Starting a
//! role session", "Ending a session's member"; RFC 0003, "`nxs prime`"; NXS-342, NXS-442): `nxs
//! member add` creates the space of the session's role for its first session and reuses it for
//! every later one, adds the session there as a reader and writes the session's role record there
//! as well as in the repository space; `nxs prime` reads the role and ticket from that record
//! only; the session writes nothing there; `nxs member remove` removes the session from it too,
//! and keeps the space.
//!
//! The device adds pm, pm adds its coder sessions, and each syncs through the in-process test
//! relay, as in `prime_role.rs`. What NoCentralDB holds is read, and a session's write past `nxs`
//! made, through the store's test helpers. Linux only, as `prime_role.rs`.

#![cfg(target_os = "linux")]

mod common;
mod prime_space;

use common::block_on;
use nexus_flow_facade::testing::ad_hoc::{ad_hoc_spaces, write_own_role, AdHocSpace};
use nexus_flow_facade::SessionId;
use prime_space::Space;

fn ad_hoc(space: &Space, session: &str) -> Vec<AdHocSpace> {
    let session: SessionId = session.parse().unwrap();
    block_on(ad_hoc_spaces(&space.pm_data(), &session))
}

#[test]
fn nxs_member_add_gives_a_session_exactly_one_ad_hoc_space_where_it_is_a_reader() {
    let space = Space::new("prime-ad-hoc-one");
    let (coder, member) = space.role_member("coder", None);

    let held = ad_hoc(&space, &coder);

    assert_eq!(held.len(), 1, "exactly one ad-hoc space: {held:?}");
    assert_eq!(held[0].role.as_deref(), Some("reader"), "{held:?}");
    let pm_view = ad_hoc(&space, &space.pm)
        .into_iter()
        .find(|s| s.space == held[0].space)
        .expect("pm holds the session's space");
    assert_eq!(pm_view.role.as_deref(), Some("admin"), "{pm_view:?}");
    assert!(
        pm_view.members.contains(&(member, "reader".to_owned())),
        "{pm_view:?}"
    );
}

#[test]
fn nxs_prime_shows_the_role_and_ticket_from_the_ad_hoc_space() {
    let space = Space::new("prime-ad-hoc-source");
    let coder = space.coder(Some(&space.ticket()));
    let session: SessionId = coder.parse().unwrap();

    block_on(write_own_role(
        &space.pm_data(),
        &session,
        space.space.parse().unwrap(),
        "pm",
    ))
    .expect("a writer of the repository space rewrites its own record there");
    let prime = space.ok(Some(&coder), &["prime"]);

    assert_eq!(prime["role"], "coder", "{prime}");
    assert_eq!(prime["role_file"], "factory/roles/coder.md");
    assert_eq!(prime["ticket"], space.ticket().as_str());
    assert_eq!(prime["ticket_key"], space.ticket_key.as_str());
}

#[test]
fn a_write_by_the_session_into_its_ad_hoc_space_is_refused() {
    let space = Space::new("prime-ad-hoc-write");
    let coder = space.coder(None);
    let held = ad_hoc(&space, &coder);
    assert_eq!(held.len(), 1, "{held:?}");

    let refused = block_on(write_own_role(
        &space.pm_data(),
        &coder.parse().unwrap(),
        held[0].space,
        "pm",
    ))
    .expect_err("a reader writes nothing");

    assert!(refused.starts_with("NotAllowed"), "{refused}");
    assert_eq!(space.ok(Some(&coder), &["prime"])["role"], "coder");
}

#[test]
fn nxs_member_remove_keeps_the_ad_hoc_space_and_nxs_member_add_reuses_it() {
    let space = Space::new("prime-ad-hoc-remove");
    let (coder, member) = space.role_member("coder", None);
    let ad_hoc_space = ad_hoc(&space, &coder)[0].space;
    space.ok(Some(&space.pm), &["member", "remove", &member]);
    let held = ad_hoc(&space, &space.pm);
    assert!(
        held.iter().any(|s| s.space == ad_hoc_space),
        "the emptied ad-hoc space is gone: {held:?}"
    );

    let (later, _) = space.role_member("coder", None);

    let held = ad_hoc(&space, &later);
    assert_eq!(held.len(), 1, "{held:?}");
    assert_eq!(held[0].space, ad_hoc_space, "the later session reuses it");
    assert_eq!(space.ok(Some(&later), &["prime"])["role"], "coder");
}
