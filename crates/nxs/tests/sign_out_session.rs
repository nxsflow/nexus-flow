//! A session's sign-in ends (RFC 0011, "Revocation", "Refreshes are serialized"; NXS-457):
//!
//! - `nxs sign-out`, run as a session, revokes its refresh token at the broker's revocation
//!   endpoint (RFC 7009) as `nexus-flow-agent` with `token_type_hint=refresh_token` and no client
//!   secret, removes `sign-in.keys` and the `[manufaktio]` table of its `member.toml`, and prints
//!   `{stage}`. A broker it cannot reach is no error: the file goes either way. A session that is
//!   not signed in prints `stage: null` and revokes nothing.
//! - A second `nxs sign-in --device` over a sign-in revokes the old refresh token first, best
//!   effort, and says in `previous_revoked` whether it did; `null` when there was none.
//! - `nxs session end` revokes the same way once the session ended, and the session's folder goes
//!   with the sign-in file.
//! - The access token a session hands to the backend is refreshed under the lock on
//!   `sign-in.lock`: two callers at once refresh once, a token with 60 seconds left is not
//!   refreshed, and a refresh the broker refuses means the session must sign in again.
//!
//! The broker and the backend are fakes (`common/manufaktio.rs`).

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/session_sign_in.rs"]
mod session_sign_in;

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use nxs::manufaktio::session::SessionSignIn;
use nxs::manufaktio::tokens::CallError;
use session_sign_in::{env, ok, Setup};

/// A session signed in to the staging stage, and its refresh token.
fn signed_in(test: &str) -> (Setup, String) {
    let s = Setup::new(test);
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    ok(&s.session(&["sign-in", "--device", "--wait"]));
    let refresh = refresh_token(&s);
    (s, refresh)
}

fn refresh_token(s: &Setup) -> String {
    let keys: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(s.sign_in_keys()).unwrap()).unwrap();
    keys["refresh_token"].as_str().unwrap().to_owned()
}

#[test]
fn sign_out_as_a_session_revokes_its_refresh_token_and_removes_its_sign_in() {
    let _env = env();
    let (s, refresh) = signed_in("sign-out-session");

    let out = ok(&s.session(&["sign-out"]));

    assert_eq!(out, serde_json::json!({"stage": "staging"}));
    let state = s.fake.state.lock().unwrap();
    assert_eq!(state.revocations.len(), 1);
    let revocation = &state.revocations[0];
    assert_eq!(revocation["token"], refresh);
    assert_eq!(revocation["token_type_hint"], "refresh_token");
    assert_eq!(revocation["client_id"], "nexus-flow-agent");
    assert!(!revocation.contains_key("client_secret"));
    drop(state);
    assert!(!s.sign_in_keys().exists());
    let member = s.member_toml();
    assert!(!member.contains("manufaktio"), "{member}");
    assert!(member.contains("relay ="), "the relay stays: {member}");
    let status = ok(&s.session(&["sync", "--status"]));
    assert!(status["signed_in_until"].is_null(), "{status}");
}

#[test]
fn sign_out_as_a_session_removes_its_sign_in_when_the_broker_cannot_be_reached() {
    let _env = env();
    let (s, _) = signed_in("sign-out-session-offline");
    s.fake.state.lock().unwrap().broker_down = true;

    let out = ok(&s.session(&["sign-out"]));

    assert_eq!(out["stage"], "staging");
    assert!(s.fake.state.lock().unwrap().revocations.is_empty());
    assert!(!s.sign_in_keys().exists());
    assert!(!s.member_toml().contains("manufaktio"));
}

#[test]
fn sign_out_as_a_session_that_is_not_signed_in_revokes_nothing() {
    let _env = env();
    let s = Setup::new("sign-out-session-none");
    ok(&s.session(&["sign-in", "--device"]));

    let out = ok(&s.session(&["sign-out"]));

    assert_eq!(out, serde_json::json!({"stage": null}));
    assert!(s.fake.state.lock().unwrap().revocations.is_empty());
    assert!(!s.sign_in_keys().exists(), "the waiting code goes too");
}

#[test]
fn session_end_revokes_the_sessions_sign_in_and_removes_its_folder() {
    let _env = env();
    let (s, refresh) = signed_in("session-end-sign-in");
    s.fake.state.lock().unwrap().broker_down = false;
    // The fake relay is unreachable, so the session ends as one with nothing to confirm.
    let out = ok(&s.session(&["session", "end", "--timeout", "5"]));

    assert_eq!(out["session"], s.session.as_str());
    assert_eq!(s.fake.state.lock().unwrap().revoked, vec![refresh]);
    assert!(!s.folder().exists());
}

#[test]
fn two_callers_at_once_refresh_the_access_token_once() {
    let _env = env();
    let (s, refresh) = signed_in("session-refresh-once");
    let sign_in = SessionSignIn::in_folder(&s.folder());
    let before = sign_in.access_token(s.host.as_ref()).unwrap();
    assert!(
        s.fake.token_requests_of("refresh_token").is_empty(),
        "a token with time left is used as it is"
    );
    s.host.advance(Duration::from_secs(241));

    let tokens: Vec<String> = (0..2)
        .map(|_| {
            let (sign_in, host) = (sign_in.clone(), Arc::clone(&s.host));
            thread::spawn(move || sign_in.access_token(host.as_ref()).unwrap())
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|t| t.join().unwrap())
        .collect();

    let refreshes = s.fake.token_requests_of("refresh_token");
    assert_eq!(refreshes.len(), 1, "{refreshes:?}");
    assert_eq!(refreshes[0]["refresh_token"], refresh);
    assert_eq!(refreshes[0]["client_id"], "nexus-flow-agent");
    assert_eq!(tokens[0], tokens[1]);
    assert_ne!(tokens[0], before);
    assert_ne!(
        refresh_token(&s),
        refresh,
        "the rotated refresh token is kept"
    );
}

#[test]
fn a_refresh_the_broker_refuses_means_signing_in_again() {
    let _env = env();
    let (s, _) = signed_in("session-refresh-refused");
    s.fake.state.lock().unwrap().refuse_refresh = true;
    s.host.advance(Duration::from_secs(300));

    let refused = SessionSignIn::in_folder(&s.folder()).access_token(s.host.as_ref());

    assert!(
        matches!(refused, Err(CallError::SignInRequired(_))),
        "{refused:?}"
    );
}

#[test]
fn a_second_device_code_revokes_the_sign_in_it_replaces() {
    let _env = env();
    let (s, refresh) = signed_in("sign-in-device-replaces");

    let out = ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));

    assert_eq!(out["previous_revoked"], true, "{out}");
    let state = s.fake.state.lock().unwrap();
    assert_eq!(state.revocations.len(), 1);
    assert_eq!(state.revocations[0]["token"], refresh);
    assert_eq!(state.revocations[0]["client_id"], "nexus-flow-agent");
    drop(state);
    let keys = std::fs::read_to_string(s.sign_in_keys()).unwrap();
    assert!(keys.contains("\"waiting\""), "{keys}");
}

#[test]
fn a_failed_revocation_does_not_block_the_new_device_code() {
    let _env = env();
    let (s, _) = signed_in("sign-in-device-revoke-down");
    s.fake.state.lock().unwrap().revoke_down = true;

    let out = ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));

    assert_eq!(out["previous_revoked"], false, "{out}");
    assert_eq!(out["state"], "waiting");
}

#[test]
fn a_first_device_code_replaces_no_sign_in() {
    let _env = env();
    let s = Setup::new("sign-in-device-first");

    let out = ok(&s.session(&["sign-in", "--device"]));
    let again = ok(&s.session(&["sign-in", "--device"]));

    assert!(out["previous_revoked"].is_null(), "{out}");
    assert!(
        again["previous_revoked"].is_null(),
        "a waiting code is no sign-in: {again}"
    );
    assert!(s.fake.state.lock().unwrap().revocations.is_empty());
}
