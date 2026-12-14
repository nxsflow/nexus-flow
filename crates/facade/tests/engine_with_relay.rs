//! `Engine::with_relay` (RFC 0001, "The library seam", "Sync", **A token-gated relay.**): the
//! same engine, syncing through a relay whose URL a function gives with a fresh token before each
//! connect, and whose admissions a second function fetches when the relay refuses a space's
//! genesis. The relay here is NoCentralDB's test relay, which creates a space only for an
//! admitted account, behind a gate that lets a connection through only with a token it holds.
//!
//! A function that answers that the sign-in is gone makes `sync` fail at once with
//! `SignInRequired`, instead of waiting for its timeout ("When the sign-in lapses"), and one that
//! answers that the key store cannot be read with `KeyStore`; each carries the function's reason
//! (NXS-503).

mod common;

use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{block_on, options, scratch};
use nexus_flow_facade::{Engine, Error, RelayError, SyncError};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::gate::Gate;
use nexus_flow_store::testing::relay::Relay;

#[test]
fn an_engine_syncs_through_a_token_gated_relay_with_the_url_and_admission_it_is_given() {
    let base = scratch("engine-with-relay");
    let setup = options(&base.join("data"));
    block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
    let relay = Arc::new(Relay::admitting());
    let gate = Gate::start(&relay.url());
    gate.accept("t1");
    let (url, calls) = (gate.url(), Arc::new(AtomicUsize::new(0)));
    let counted = Arc::clone(&calls);
    let admitting = Arc::clone(&relay);

    let engine = block_on(Engine::open_with(&base.join("repo"), setup)).unwrap();
    let mut engine = block_on(engine.with_relay(
        move || {
            counted.fetch_add(1, Ordering::SeqCst);
            std::future::ready(Ok(format!("{url}?access_token=t1")))
        },
        move |identity: String| {
            std::future::ready(
                admitting
                    .admission(&identity)
                    .map_err(|_| RelayError::Unavailable),
            )
        },
    ))
    .unwrap();
    let status = block_on(engine.sync(Some(Duration::from_secs(30)))).unwrap();

    assert_eq!(status.unconfirmed, 0);
    assert!(status.refused.is_empty(), "{:?}", status.refused);
    assert!(calls.load(Ordering::SeqCst) >= 1);
    assert!(
        gate.targets().iter().all(|t| t == "/?access_token=t1"),
        "{:?}",
        gate.targets()
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_relay_function_that_needs_a_sign_in_fails_the_sync_at_once() {
    let base = scratch("engine-with-relay-sign-in");
    let setup = options(&base.join("data"));
    block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();

    let engine = block_on(Engine::open_with(&base.join("repo"), setup)).unwrap();
    let mut engine = block_on(engine.with_relay(
        || {
            std::future::ready(Err::<String, _>(RelayError::SignInRequired(
                "manufakt.io's backend answered 403 RelayTokenRefused to relayApi.token".to_owned(),
            )))
        },
        |_: String| std::future::ready(Err::<String, _>(RelayError::Unavailable)),
    ))
    .unwrap();
    let started = Instant::now();
    let err = block_on(engine.sync(Some(Duration::from_secs(60)))).unwrap_err();

    match &err {
        Error::Sync(SyncError::SignInRequired { reason }) => assert_eq!(
            reason,
            "manufakt.io's backend answered 403 RelayTokenRefused to relayApi.token"
        ),
        other => panic!("{other:?}"),
    }
    assert!(started.elapsed() < Duration::from_secs(30));
    assert!(err.to_string().contains("nxs sign-in"), "{err}");
    assert!(err.to_string().contains("403"), "{err}");
    fs::remove_dir_all(&base).unwrap();
}

/// NXS-503: a relay function whose key store cannot be read fails the sync at once with
/// `KeyStore` and the key store's reason, not with `SignInRequired`.
#[test]
fn a_relay_function_whose_key_store_cannot_be_read_fails_the_sync_with_key_store() {
    let base = scratch("engine-with-relay-key-store");
    let setup = options(&base.join("data"));
    block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();

    let engine = block_on(Engine::open_with(&base.join("repo"), setup)).unwrap();
    let mut engine = block_on(engine.with_relay(
        || {
            std::future::ready(Err::<String, _>(RelayError::KeyStore(
                "the keychain is locked".to_owned(),
            )))
        },
        |_: String| std::future::ready(Err::<String, _>(RelayError::Unavailable)),
    ))
    .unwrap();
    let started = Instant::now();
    let err = block_on(engine.sync(Some(Duration::from_secs(60)))).unwrap_err();

    match &err {
        Error::Sync(SyncError::KeyStore { reason }) => {
            assert_eq!(reason, "the keychain is locked")
        }
        other => panic!("{other:?}"),
    }
    assert!(started.elapsed() < Duration::from_secs(30));
    assert!(!err.to_string().contains("nxs sign-in"), "{err}");
    fs::remove_dir_all(&base).unwrap();
}
