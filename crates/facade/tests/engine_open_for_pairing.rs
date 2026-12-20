//! `Engine::open_for_pairing_in_memory` and `Engine::wait_for_pairing` (NXS-535; RFC 0012, "What
//! the browser package builds"): an engine on a database opened for pairing has no account
//! identity until a device of the person's account paired it, and its wait refuses an identity
//! that is not 64 hex digits before anything reaches the relay. The full round through a relay is
//! the store's `memory_pairing.rs`.

mod common;

use common::block_on;
use nexus_flow_facade::{Engine, Error, PairingError, RelayError};

async fn nowhere() -> Result<String, RelayError> {
    Ok("ws://127.0.0.1:9".to_owned())
}

#[test]
fn an_engine_opened_for_pairing_has_no_account_identity_but_an_invitation() {
    let engine = block_on(Engine::open_for_pairing_in_memory(nowhere)).unwrap();
    assert_eq!(engine.account_identity(), None);
    assert!(!block_on(engine.invitation()).invitation.trim().is_empty());
}

#[test]
fn a_wait_for_no_identity_is_refused_as_invalid() {
    let engine = block_on(Engine::open_for_pairing_in_memory(nowhere)).unwrap();
    let refused = block_on(engine.wait_for_pairing("not hex"));
    assert!(
        matches!(
            refused,
            Err(Error::RelayPairing(PairingError::Invalid { .. }))
        ),
        "{refused:?}"
    );
}

#[test]
fn pairing_a_text_that_is_no_invitation_is_refused_as_invalid() {
    let engine = block_on(Engine::open_in_memory(nowhere)).unwrap();
    let refused = block_on(engine.pair_through_relay("no invitation"));
    assert!(
        matches!(
            refused,
            Err(Error::RelayPairing(PairingError::Invalid { .. }))
        ),
        "{refused:?}"
    );
}

#[test]
fn a_request_for_no_identity_is_refused_as_invalid() {
    let engine = block_on(Engine::open_for_pairing_in_memory(nowhere)).unwrap();
    let refused = block_on(engine.request_account_pairing("not hex"));
    assert!(
        matches!(
            refused,
            Err(Error::RelayPairing(PairingError::Invalid { .. }))
        ),
        "{refused:?}"
    );
}

#[test]
fn a_device_s_request_for_no_identity_is_refused_as_invalid() {
    // `Engine::device_request_pairing` (NXS-573), the native device's request to the account's
    // mailbox; the full round through a relay is nxs's `sync_setup_both.rs`.
    let engine = block_on(Engine::open_for_pairing_in_memory(nowhere)).unwrap();
    let refused = block_on(engine.device_request_pairing("not hex"));
    assert!(
        matches!(
            refused,
            Err(Error::RelayPairing(PairingError::Invalid { .. }))
        ),
        "{refused:?}"
    );
}

#[test]
fn an_engine_waiting_to_be_paired_follows_no_mailbox() {
    let engine = block_on(Engine::open_for_pairing_in_memory(nowhere)).unwrap();
    let refused = block_on(engine.follow_account_requests());
    assert!(
        matches!(
            refused,
            Err(Error::RelayPairing(PairingError::NotAllowed { .. }))
        ),
        "{:?}",
        refused.map(|_| ())
    );
    assert!(matches!(
        engine.account_requests(),
        Err(Error::RelayPairing(PairingError::NotAllowed { .. }))
    ));
}
