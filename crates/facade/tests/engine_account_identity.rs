//! The account's identity on the seam (NoCentralDB RFC 0015, "In the SDK"; NXS-294): `init_with`
//! reports it, `Engine::device_pair` and `Engine::device_join_complete_with` report the identity
//! of the account the device joined, and `Engine::members` gives it on the members of this
//! device's own account only. It is 64 lowercase hex digits, the same on every device of the
//! account, and `None` while a device waits to be paired.

mod common;

use std::fs;

use common::{block_on, options, scratch};
use nexus_flow_facade::{init_with, Engine};
use nexus_flow_store::testing;

fn hex64(identity: &str) {
    assert_eq!(identity.len(), 64, "{identity}");
    assert!(
        identity
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
        "{identity}"
    );
}

#[test]
fn init_reports_the_accounts_identity_and_a_rerun_the_same() {
    let base = scratch("engine-identity-init");
    let repo = base.join("repo");

    let first = block_on(init_with(&repo, options(&base.join("data")))).unwrap();
    let again = block_on(init_with(&repo, options(&base.join("data")))).unwrap();

    let identity = first.account_identity.expect("the device has an account");
    hex64(&identity);
    assert_eq!(again.account_identity.as_deref(), Some(identity.as_str()));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_joined_device_reports_the_identity_of_the_account_it_joined() {
    let base = scratch("engine-identity-join");
    let repo = base.join("repo");
    let report = block_on(init_with(&repo, options(&base.join("data")))).unwrap();
    let identity = report.account_identity.unwrap();
    let first = block_on(Engine::open_with(&repo, options(&base.join("data")))).unwrap();

    let requested = block_on(Engine::device_join_request_with(
        &repo,
        options(&base.join("new-data")),
    ))
    .unwrap();
    let paired = block_on(first.device_pair(&requested.invitation)).unwrap();
    let completed = block_on(Engine::device_join_complete_with(
        &repo,
        options(&base.join("new-data")),
        &paired.answer,
    ))
    .unwrap();

    assert_eq!(requested.account_identity, None);
    assert_eq!(paired.account_identity.as_deref(), Some(identity.as_str()));
    assert_eq!(
        completed.account_identity.as_deref(),
        Some(identity.as_str())
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn members_name_the_identity_of_this_devices_account_only() {
    let base = scratch("engine-identity-members");
    let repo = base.join("repo");
    let report = block_on(init_with(&repo, options(&base.join("data")))).unwrap();
    let identity = report.account_identity.unwrap();
    let invitation = block_on(testing::other_device(&base.join("other")));
    let fingerprint = testing::fingerprint(&invitation);
    let engine = block_on(Engine::open_with(&repo, options(&base.join("data")))).unwrap();
    block_on(engine.member_add(&invitation, "developer", None, None, Some(&fingerprint))).unwrap();

    let members = block_on(engine.members()).unwrap();

    let own = members
        .iter()
        .find(|m| m.role.as_deref() == Some("owner"))
        .unwrap();
    let other = members
        .iter()
        .find(|m| m.role.as_deref() == Some("developer"))
        .unwrap();
    assert_eq!(own.account_identity.as_deref(), Some(identity.as_str()));
    assert_eq!(other.account_identity, None);
    fs::remove_dir_all(&base).unwrap();
}
