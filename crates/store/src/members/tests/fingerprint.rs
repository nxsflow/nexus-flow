//! Adding another developer's device (RFC 0001, "Adding another developer's device"): a member of
//! an account this device does not know is added only with the fingerprint a person compared,
//! and only when it matches the one computed from the invitation. A member of an account this
//! device knows needs none. A refusal changes nothing.

use super::add::find;
use super::{block_on, Repo};
use crate::members::{MemberError, MemberKind};
use crate::testing;

#[test]
fn another_accounts_device_is_added_with_its_fingerprint() {
    let repo = Repo::new("member-fingerprint-added");
    let invitation = block_on(testing::other_device(&repo.base.join("other")));
    let fingerprint = testing::fingerprint(&invitation);

    let added = repo.add_confirmed(&invitation, &fingerprint).unwrap();

    assert_eq!(added.kind, MemberKind::Device);
    assert_eq!(added.role.as_deref(), Some("developer"));
    assert_eq!(added.account, fingerprint);
    assert_eq!(find(&repo.list(), &added.member), &added);
}

#[test]
fn a_fingerprint_that_does_not_match_is_refused_and_nothing_changes() {
    let repo = Repo::new("member-fingerprint-mismatch");
    let invitation = block_on(testing::other_device(&repo.base.join("other")));
    let other = block_on(testing::other_device(&repo.base.join("third")));
    let wrong = testing::fingerprint(&other);
    let before = repo.list();

    let err = repo.add_confirmed(&invitation, &wrong).unwrap_err();

    assert!(matches!(err, MemberError::FingerprintMismatch), "{err:?}");
    assert!(
        !err.to_string().contains(&testing::fingerprint(&invitation)),
        "the refusal must not show the fingerprint to copy: {err}"
    );
    assert_eq!(repo.list(), before);
}

#[test]
fn the_fingerprint_is_compared_without_its_spaces() {
    let repo = Repo::new("member-fingerprint-spaces");
    let invitation = block_on(testing::other_device(&repo.base.join("other")));
    let fingerprint: String = testing::fingerprint(&invitation)
        .split_whitespace()
        .collect();

    let added = repo.add_confirmed(&invitation, &fingerprint).unwrap();

    assert_eq!(added.role.as_deref(), Some("developer"));
}

#[test]
fn a_known_account_needs_no_fingerprint() {
    let repo = Repo::new("member-fingerprint-known");
    let other = repo.base.join("other");
    let invitation = block_on(testing::other_device(&other));
    repo.add_confirmed(&invitation, &testing::fingerprint(&invitation))
        .unwrap();
    let agent = block_on(testing::other_account_agent(
        &other,
        &repo.base.join("agent"),
    ));

    let added = repo.add(&agent, "pm", None).unwrap();

    assert_eq!(added.kind, MemberKind::Agent);
    assert_eq!(added.account, testing::fingerprint(&invitation));
}

#[test]
fn a_fingerprint_that_does_not_match_is_refused_for_a_known_account_too() {
    let repo = Repo::new("member-fingerprint-own-mismatch");
    let invitation = repo.agent("pm");
    let other = block_on(testing::other_device(&repo.base.join("other")));
    let before = repo.list();

    let err = repo
        .add_confirmed(&invitation, &testing::fingerprint(&other))
        .unwrap_err();

    assert!(matches!(err, MemberError::FingerprintMismatch), "{err:?}");
    assert_eq!(repo.list(), before);
}
