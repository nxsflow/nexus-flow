//! The kinds a pairing call rejects with (NXS-535; RFC 0012, "What the browser package builds"),
//! tested natively: a page tells a second wait or request on the same database, or a call the
//! database does not allow (`not-allowed`), a wait or request that lapsed or was withdrawn
//! (`pairing-expired`), a declined request (`pairing-declined`), a relay that holds no mailbox for
//! the account (`no-mailbox`), an identity, invitation or word that is not one (`invalid`), and an
//! answer or mailbox record that does not hold for the account (`invalid-certificate`), each from
//! the others.

use nexus_flow_browser::failure;
use nexus_flow_facade::{Error, PairingError};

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
    assert_eq!(kind(PairingError::Expired), "pairing-expired");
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
