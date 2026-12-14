//! `nxs session request-pairing [--timeout <seconds>]` (RFC 0011, "Joining the person's account
//! without a scan"): pm's session, signed in to manufakt.io, learns the person's account identity
//! from `relayApi.accountIdentity`, posts its invitation to the account's pairing mailbox at the
//! stage's relay, and prints JSON lines: `waiting` with its fingerprint as digits and words, then
//! `paired` with its certified invitation. A relay without the account's mailbox is `not_found`,
//! a backend that knows no account `not_found` too, a session not signed in `sign_in_required`,
//! and a role session or no session at all `validation`.
//!
//! The broker, the backend and the relay's gate are fakes (`common/manufaktio.rs`), in front of
//! NoCentralDB's test relay; every test of this file holds [`env`] while it runs.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/session_sign_in.rs"]
mod session_sign_in;

use manufaktio::Known;
use session_sign_in::{env, error, ok, run, Setup};

/// An account identity the test relay holds no mailbox for.
const IDENTITY: &str = "abababababababababababababababababababababababababababababababab";

/// pm's session signed in to the staging stage, whose relay is the fake's gate, with a backend
/// that knows the person's account `IDENTITY`.
fn signed_in(test: &str) -> Setup {
    let s = Setup::with_gate(test);
    s.fake.state.lock().unwrap().known = Known::Identity(IDENTITY.to_owned());
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    ok(&s.session(&["sign-in", "--device", "--wait"]));
    s
}

#[test]
fn a_relay_without_the_accounts_mailbox_is_not_found_and_says_to_open_the_requests_once() {
    let _env = env();
    let s = signed_in("session-request-pairing-no-mailbox");

    let err = error(&s.session(&["session", "request-pairing", "--timeout", "30"]));

    assert_eq!(err["kind"], "not_found", "{err}");
    assert!(
        err["msg"]
            .as_str()
            .unwrap()
            .contains("nxs member requests"),
        "{err}"
    );
    let methods = s.fake.methods();
    assert!(
        methods.iter().any(|m| m == "relayApi.accountIdentity"),
        "{methods:?}"
    );
}

#[test]
fn a_backend_that_knows_no_account_is_not_found_and_says_a_device_signs_in_first() {
    let _env = env();
    let s = signed_in("session-request-pairing-no-account");
    s.fake.state.lock().unwrap().known = Known::Unknown;

    let err = error(&s.session(&["session", "request-pairing"]));

    assert_eq!(err["kind"], "not_found", "{err}");
    assert!(
        err["msg"].as_str().unwrap().contains("nxs sign-in"),
        "{err}"
    );
}

#[test]
fn a_session_not_signed_in_is_sign_in_required() {
    let _env = env();
    let s = Setup::with_gate("session-request-pairing-not-signed-in");

    let err = error(&s.session(&["session", "request-pairing"]));

    assert_eq!(err["kind"], "sign_in_required", "{err}");
}

#[test]
fn a_role_session_is_refused_with_validation() {
    let _env = env();
    let s = Setup::with_gate("session-request-pairing-role");
    let started = ok(&s.device(&["session", "start"]));
    let role = started["session"].as_str().unwrap();

    let err = error(&run(
        &s.host,
        &s.base,
        &s.repo,
        Some(role),
        &["session", "request-pairing"],
    ));

    assert_eq!(err["kind"], "validation", "{err}");
}

#[test]
fn outside_a_session_it_is_refused_with_validation() {
    let _env = env();
    let s = Setup::with_gate("session-request-pairing-device");

    let err = error(&s.device(&["session", "request-pairing"]));

    assert_eq!(err["kind"], "validation", "{err}");
}
