//! A session signed in to manufakt.io on the seam (RFC 0011, "Reaching manufakt.io's relay";
//! NXS-404): the session's `member.toml` names the stage's relay and its `[manufaktio]` table,
//! and the session reaches that relay as a signed-in device does, only through the relay function
//! `Engine::with_relay` gives it: a plain open connects to no relay without a token.
//! `Engine::sync_status` reports the session's `sign_in` from what the last renewal recorded with
//! `record_session_sign_in`, and a relay set elsewhere with `set_session_relay` leaves the session
//! with no sign-in to manufakt.io.
//!
//! The relay here is NoCentralDB's test relay behind a gate that lets a connection through only
//! with a token it holds. Only the one test that sets `NXS_SESSION` and `NXS_DATA_DIR` reads the
//! environment; the others name everything through `Options`.

mod common;

use std::fs;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    record_session_admission, record_session_sign_in, set_session_manufaktio, set_session_relay,
    Admission, AdmissionOutcome, Engine, Error, RelayError, RelayUrl, SignIn, SyncError,
};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::gate::Gate;
use nexus_flow_store::testing::relay::Relay;

/// When the session's sign-in ends in these tests, in seconds since the Unix epoch.
const UNTIL: u64 = 1_797_000_000;

#[test]
fn a_signed_in_session_reports_its_sign_in_from_the_last_renewal_until_it_syncs_elsewhere() {
    let base = scratch("engine-session-manufaktio-status");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    let started = block_on(Engine::session_start_with(&repo, setup.clone())).unwrap();
    let stage: RelayUrl = "wss://sync.staging.example/".parse().unwrap();
    let elsewhere: RelayUrl = "wss://relay.example.org".parse().unwrap();
    set_session_manufaktio(&setup, &started.session, "staging", &stage, UNTIL).unwrap();

    std::env::set_var("NXS_DATA_DIR", base.join("data"));
    std::env::set_var("NXS_SESSION", started.session.as_str());
    let signed_in = block_on(Engine::sync_status(&repo));
    record_session_sign_in(&setup, &started.session, SignIn::Required).unwrap();
    let refused = Admission {
        outcome: AdmissionOutcome::Refused,
        status: Some(503),
        error: Some("Unavailable".to_owned()),
    };
    record_session_admission(&setup, &started.session, refused.clone()).unwrap();
    let required = block_on(Engine::sync_status(&repo));
    set_session_relay(&setup, &started.session, &elsewhere).unwrap();
    let moved = block_on(Engine::sync_status(&repo));
    std::env::remove_var("NXS_SESSION");
    std::env::remove_var("NXS_DATA_DIR");

    let signed_in = signed_in.unwrap();
    assert_eq!(signed_in.relay, Some(stage));
    assert_eq!(signed_in.sign_in, Some(SignIn::SignedIn));
    assert_eq!(signed_in.signed_in_until, Some(UNTIL));
    let required = required.unwrap();
    assert_eq!(required.sign_in, Some(SignIn::Required));
    assert_eq!(signed_in.admission, None, "no admission was asked for yet");
    assert_eq!(required.admission, Some(refused));
    let member_toml = base
        .join("data")
        .join("sessions")
        .join(started.session.as_str())
        .join("member.toml");
    let text = fs::read_to_string(&member_toml).unwrap();
    assert!(
        !text.contains("admission"),
        "member.toml stays as an older nxs reads it: {text}"
    );
    let moved = moved.unwrap();
    assert_eq!(moved.relay, Some(elsewhere));
    assert_eq!(moved.sign_in, None, "a relay elsewhere has no sign-in");
    assert_eq!(moved.signed_in_until, None);
    assert_eq!(moved.admission, None);
    let device = block_on(Engine::sync_status_with(&repo, setup)).unwrap();
    assert_eq!(
        device.sign_in, None,
        "the session's sign-in is not the device's"
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_signed_in_session_reaches_its_relay_only_through_the_relay_function() {
    let base = scratch("engine-session-manufaktio-relay");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    let started = block_on(Engine::session_start_with(&repo, setup.clone())).unwrap();
    let relay = Arc::new(Relay::admitting());
    let gate = Gate::start(&relay.url());
    gate.accept("t1");
    let url = gate.url();
    let stage: RelayUrl = url.parse().unwrap();
    set_session_manufaktio(&setup, &started.session, "staging", &stage, UNTIL).unwrap();

    let device = block_on(Engine::open_with(&repo, setup)).unwrap();
    let session = block_on(device.as_session(started.session)).unwrap();
    thread::sleep(Duration::from_millis(500));
    let plain = gate.targets();
    let mut session = block_on(session.with_relay(
        move || std::future::ready(Ok(format!("{url}?access_token=t1"))),
        |_: String| std::future::ready(Err::<String, _>(RelayError::Unavailable)),
    ))
    .unwrap();
    let _ = block_on(session.sync(Some(Duration::from_secs(2))));

    assert!(plain.is_empty(), "a plain open connected: {plain:?}");
    let targets = gate.targets();
    assert!(!targets.is_empty(), "the relay function was not used");
    assert!(
        targets.iter().all(|t| t == "/?access_token=t1"),
        "{targets:?}"
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_session_whose_relay_function_needs_a_sign_in_fails_the_sync_at_once() {
    let base = scratch("engine-session-manufaktio-sign-in");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    let started = block_on(Engine::session_start_with(&repo, setup.clone())).unwrap();
    let stage: RelayUrl = "wss://sync.staging.example/".parse().unwrap();
    set_session_manufaktio(&setup, &started.session, "staging", &stage, UNTIL).unwrap();

    let device = block_on(Engine::open_with(&repo, setup)).unwrap();
    let session = block_on(device.as_session(started.session)).unwrap();
    let mut session = block_on(session.with_relay(
        || {
            std::future::ready(Err::<String, _>(RelayError::SignInRequired(
                "the broker refused the sign-in (invalid_grant)".to_owned(),
            )))
        },
        |_: String| std::future::ready(Err::<String, _>(RelayError::Unavailable)),
    ))
    .unwrap();
    let begun = Instant::now();
    let err = block_on(session.sync(Some(Duration::from_secs(60)))).unwrap_err();

    assert!(
        matches!(err, Error::Sync(SyncError::SignInRequired { .. })),
        "{err:?}"
    );
    assert!(err.to_string().contains("invalid_grant"), "{err}");
    assert!(begun.elapsed() < Duration::from_secs(30));
    fs::remove_dir_all(&base).unwrap();
}
