//! The kinds a pairing call rejects with (NXS-535; RFC 0012, "What the browser package builds"),
//! tested natively: a page tells a second wait or request on the same database, or a call the
//! database does not allow (`not-allowed`), a wait or request that lapsed or was withdrawn
//! (`pairing-expired`), a declined request (`pairing-declined`), a relay that holds no mailbox for
//! the account (`no-mailbox`), an identity, invitation or word that is not one (`invalid`), and an
//! answer or mailbox record that does not hold for the account (`invalid-certificate`), each from
//! the others. A request by two typed words rejects with the kinds of RFC 0012, "manufakt.io's
//! constraints for the page", point 4 (NXS-578): `pairing-lapsed`, `pairing-withdrawn`,
//! `pairing-not-waiting`, `pairing-declined`, and `wrong-word` with the position and the tries
//! left, never a word. An agent's request is accepted into spaces, each with its NoCentralDB role,
//! as `accept(answers, { spaces: [{ space, role }] })` names them (NoCentralDB NOC-1004); without
//! options it is accepted as before.

use nexus_flow_browser::{accept_spaces, failure, rejection};
use nexus_flow_facade::{Error, PairingClosed, PairingError, PairingSpaceRole};

fn kind(error: PairingError) -> &'static str {
    failure(&Error::RelayPairing(error)).kind
}

fn message() -> String {
    "what the SDK said".to_owned()
}

#[test]
fn each_pairing_failure_rejects_with_a_kind_of_its_own() {
    assert_eq!(
        kind(PairingError::NotAllowed { message: message() }),
        "not-allowed"
    );
    assert_eq!(
        kind(PairingError::Expired { reason: None }),
        "pairing-expired"
    );
    assert_eq!(kind(PairingError::Declined), "pairing-declined");
    assert_eq!(kind(PairingError::NoMailbox), "no-mailbox");
    assert_eq!(
        kind(PairingError::Invalid { message: message() }),
        "invalid"
    );
    assert_eq!(
        kind(PairingError::Certificate { message: message() }),
        "invalid-certificate"
    );
    assert_eq!(kind(PairingError::Database { message: message() }), "other");
}

#[test]
fn a_pairing_failure_keeps_the_sdks_message() {
    let refused = failure(&Error::RelayPairing(PairingError::NotAllowed {
        message: message(),
    }));
    assert_eq!(refused.message, "what the SDK said");
}

#[test]
fn a_request_by_two_typed_words_rejects_with_the_kinds_of_the_one_page() {
    assert_eq!(kind(PairingError::Lapsed), "pairing-lapsed");
    assert_eq!(kind(PairingError::Withdrawn), "pairing-withdrawn");
    assert_eq!(kind(PairingError::Answered), "pairing-answered");
    assert_eq!(
        kind(PairingError::NotWaiting { message: message() }),
        "pairing-not-waiting"
    );
    assert_eq!(kind(PairingError::Declined), "pairing-declined");
}

#[test]
fn a_wrong_word_carries_its_position_and_the_tries_left_and_never_a_word() {
    let wrong = rejection(&Error::RelayPairing(PairingError::WrongWord {
        message: "the second word does not match".to_owned(),
        position: Some(21),
        tries_left: 2,
    }));

    assert_eq!(wrong.kind, "wrong-word");
    assert_eq!(
        serde_json::to_value(&wrong).unwrap(),
        serde_json::json!({
            "kind": "wrong-word",
            "message": "word 21 does not match; 2 of 3 tries left, and the request stays open",
            "position": 21,
            "triesLeft": 2,
        })
    );
    let other =
        serde_json::to_value(rejection(&Error::RelayPairing(PairingError::Lapsed))).unwrap();
    assert_eq!(
        other,
        serde_json::json!({
            "kind": "pairing-lapsed",
            "message": "the pairing request lapsed after 10 minutes; start pairing again on the asking side",
        }),
        "only a wrong word carries a position"
    );
}

const SPACE: &str = "00112233445566778899aabbccddeeff";
const AD_HOC: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f0";

#[test]
fn accept_takes_the_spaces_an_agent_joins_each_with_its_role() {
    let spaces = accept_spaces(&serde_json::json!({
        "spaces": [
            { "space": SPACE, "role": "admin" },
            { "space": AD_HOC, "role": "reader" },
        ]
    }))
    .unwrap();

    assert_eq!(
        spaces,
        vec![
            (SPACE.parse().unwrap(), PairingSpaceRole::Admin),
            (AD_HOC.parse().unwrap(), PairingSpaceRole::Reader),
        ]
    );
}

#[test]
fn accept_without_options_or_spaces_names_no_space_as_a_devices_accept_does() {
    assert_eq!(accept_spaces(&serde_json::Value::Null).unwrap(), vec![]);
    assert_eq!(accept_spaces(&serde_json::json!({})).unwrap(), vec![]);
    assert_eq!(
        accept_spaces(&serde_json::json!({ "spaces": [] })).unwrap(),
        vec![]
    );
}

#[test]
fn a_space_without_a_role_is_a_writer_as_nocentraldb_has_it() {
    let spaces = accept_spaces(&serde_json::json!({ "spaces": [{ "space": SPACE }] })).unwrap();
    assert_eq!(
        spaces,
        vec![(SPACE.parse().unwrap(), PairingSpaceRole::Writer)]
    );
}

#[test]
fn a_space_or_role_that_is_none_rejects_as_invalid() {
    for options in [
        serde_json::json!({ "spaces": [{ "space": "no space", "role": "admin" }] }),
        serde_json::json!({ "spaces": [{ "space": SPACE, "role": "owner" }] }),
        serde_json::json!({ "spaces": [{ "role": "admin" }] }),
        serde_json::json!({ "spaces": SPACE }),
        serde_json::json!("spaces"),
    ] {
        let refused = accept_spaces(&options).unwrap_err();
        assert_eq!(refused.kind, "invalid", "{options}");
    }
}

#[test]
fn a_wait_that_ended_says_why_in_its_message() {
    for (reason, says) in [
        (PairingClosed::Lapsed, "it lapsed after 10 minutes"),
        (PairingClosed::Withdrawn, "the asking side withdrew it"),
        (
            PairingClosed::Answered,
            "another device of the account already answered it",
        ),
        (
            PairingClosed::NotWaiting,
            "the other device no longer waits for an answer from this account",
        ),
    ] {
        let ended = failure(&Error::RelayPairing(PairingError::Expired {
            reason: Some(reason),
        }));
        assert_eq!(ended.kind, "pairing-expired");
        assert!(
            ended.message.contains(says),
            "{reason:?}: {}",
            ended.message
        );
    }
}
