//! `nxs sync` as a session signed in to manufakt.io (RFC 0011, "Reaching manufakt.io's relay";
//! NXS-404): the session's relay function calls `relayApi.token` at the stage's backend with the
//! session's access token from `sign-in.keys` as `Authorization: Bearer`, and gives the stage's
//! relay URL with the relay token as `?access_token=`. A 401 refreshes the access token once,
//! under the lock on `sign-in.lock`, and tries again; a 403 or a refresh the broker refuses fails
//! the sync at once with `sign_in_required`, which `nxs sync --status` then reports as `sign_in:
//! "required"`; a 503 is tried again by the SDK's backoff. A sign-in of another stage gives no
//! token, and a relay set elsewhere with `--relay` has no sign-in.
//!
//! pm's session here waits to be paired and holds none of the repository's spaces, so a sync
//! that reaches the relay still ends in `timeout`. The broker, the backend and the relay's gate
//! are fakes (`common/manufaktio.rs`); every test of this file holds [`env`] while it runs.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/session_sign_in.rs"]
mod session_sign_in;

use std::fs;
use std::time::{Duration, Instant};

use common::{json, stdout};
use nxs::manufaktio::session::SessionSignIn;
use session_sign_in::{env, error, ok, Setup};

/// A session signed in to the staging stage, whose relay is the fake's gate.
fn signed_in(test: &str) -> Setup {
    let s = Setup::with_gate(test);
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    ok(&s.session(&["sign-in", "--device", "--wait"]));
    s
}

/// The access token `sign-in.keys` holds.
fn access_token(s: &Setup) -> String {
    let keys: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(s.sign_in_keys()).unwrap()).unwrap();
    keys["access_token"].as_str().unwrap().to_owned()
}

/// The bearers the backend's `relayApi.token` was called with, in order.
fn token_bearers(s: &Setup) -> Vec<String> {
    let state = s.fake.state.lock().unwrap();
    state
        .calls
        .iter()
        .filter(|(method, _)| method == "relayApi.token")
        .map(|(_, bearer)| bearer.clone())
        .collect()
}

#[test]
fn a_signed_in_session_syncs_through_the_stage_s_relay_with_a_relay_token() {
    let _env = env();
    let s = signed_in("sync-session-manufaktio");
    let access = access_token(&s);

    let out = s.session(&["sync", "--timeout", "2"]);

    assert_eq!(json(&out)["error"]["kind"], "timeout", "{}", stdout(&out));
    let bearers = token_bearers(&s);
    assert!(!bearers.is_empty(), "relayApi.token was not called");
    assert!(bearers.iter().all(|b| *b == access), "{bearers:?}");
    let targets = s.gate.as_ref().unwrap().targets();
    assert!(!targets.is_empty(), "nothing reached the stage's relay");
    assert!(
        targets
            .iter()
            .all(|t| t.starts_with("/?access_token=relay")),
        "{targets:?}"
    );
    assert!(
        !stdout(&out).contains(&access),
        "the access token was printed"
    );
    let status = ok(&s.session(&["sync", "--status"]));
    assert_eq!(status["sign_in"], "signed_in");
}

#[test]
fn a_relay_token_refused_with_403_fails_the_session_s_sync_at_once_with_sign_in_required() {
    let _env = env();
    let s = signed_in("sync-session-manufaktio-403");
    s.fake.state.lock().unwrap().token_status = Some(403);
    let started = Instant::now();

    let err = error(&s.session(&["sync", "--timeout", "60"]));

    assert_eq!(err["kind"], "sign_in_required", "{err}");
    // NXS-503: the message names the status and the method that answered it.
    let msg = err["msg"].as_str().unwrap();
    assert!(
        msg.contains("403") && msg.contains("relayApi.token"),
        "{msg}"
    );
    assert!(started.elapsed() < Duration::from_secs(30));
    let status = ok(&s.session(&["sync", "--status"]));
    assert_eq!(status["sign_in"], "required");
    assert!(s.member_toml().contains("sign_in = \"required\""));
    let device = ok(&s.device(&["sync", "--status"]));
    assert!(device["sign_in"].is_null(), "{device}");
}

#[test]
fn a_401_refreshes_the_session_s_access_token_once_and_tries_again() {
    let _env = env();
    let s = signed_in("sync-session-manufaktio-401");
    let before = access_token(&s);
    s.fake.expire_access_tokens();

    let out = s.session(&["sync", "--timeout", "2"]);

    assert_eq!(json(&out)["error"]["kind"], "timeout", "{}", stdout(&out));
    let bearers = token_bearers(&s);
    assert_eq!(bearers.first(), Some(&before), "{bearers:?}");
    let after = access_token(&s);
    assert_ne!(after, before, "the refreshed token was not kept");
    assert_eq!(bearers.get(1), Some(&after), "{bearers:?}");
    let refreshes = s.fake.token_requests_of("refresh_token");
    assert_eq!(refreshes.len(), 1, "{refreshes:?}");
    assert_eq!(refreshes[0]["client_id"], "nexus-flow-agent");
    assert!(s
        .gate
        .as_ref()
        .unwrap()
        .targets()
        .iter()
        .any(|t| t.starts_with("/?access_token=relay")));
}

#[test]
fn a_refresh_the_broker_refuses_fails_the_session_s_sync_with_sign_in_required() {
    let _env = env();
    let s = signed_in("sync-session-manufaktio-refresh");
    s.fake.expire_access_tokens();
    s.fake.state.lock().unwrap().refuse_refresh = true;

    let err = error(&s.session(&["sync", "--timeout", "60"]));

    assert_eq!(err["kind"], "sign_in_required", "{err}");
    // NXS-503: the message names the broker's refusal and its reason.
    let msg = err["msg"].as_str().unwrap();
    assert!(
        msg.contains("the broker refused") && msg.contains("invalid_grant"),
        "{msg}"
    );
    let status = ok(&s.session(&["sync", "--status"]));
    assert_eq!(status["sign_in"], "required");
}

/// NXS-503: a backend that answers `relayApi.token` with 401 again after the session's access
/// token was refreshed fails the sync with `sign_in_required`, whose message names the second 401.
#[test]
fn a_second_401_after_the_session_s_refresh_names_the_status_and_the_method() {
    let _env = env();
    let s = signed_in("sync-session-manufaktio-401-twice");
    s.fake.state.lock().unwrap().token_status = Some(401);

    let err = error(&s.session(&["sync", "--timeout", "60"]));

    assert_eq!(err["kind"], "sign_in_required", "{err}");
    let msg = err["msg"].as_str().unwrap();
    assert!(
        msg.contains("401") && msg.contains("relayApi.token") && msg.contains("renewed"),
        "{msg}"
    );
}

#[test]
fn a_backend_that_answers_503_is_tried_again_and_the_session_s_sync_times_out() {
    let _env = env();
    let s = signed_in("sync-session-manufaktio-503");
    s.fake.state.lock().unwrap().token_status = Some(503);

    let err = error(&s.session(&["sync", "--timeout", "2"]));

    assert_eq!(err["kind"], "timeout", "{err}");
    assert!(!token_bearers(&s).is_empty());
    let status = ok(&s.session(&["sync", "--status"]));
    assert_eq!(status["sign_in"], "signed_in");
}

#[test]
fn a_sign_in_of_another_stage_gives_no_token() {
    let _env = env();
    let s = signed_in("sync-session-manufaktio-stage");
    let keys = fs::read_to_string(s.sign_in_keys()).unwrap();
    let other = keys.replace("\"stage\":\"staging\"", "\"stage\":\"prod\"");
    assert_ne!(keys, other);
    fs::write(s.sign_in_keys(), other).unwrap();

    let err = error(&s.session(&["sync", "--timeout", "60"]));

    assert_eq!(err["kind"], "sign_in_required", "{err}");
    assert!(token_bearers(&s).is_empty(), "a token was asked for");
}

#[test]
fn a_session_that_syncs_elsewhere_has_no_sign_in_and_gets_no_token() {
    let _env = env();
    let s = signed_in("sync-session-manufaktio-elsewhere");

    let set = ok(&s.session(&["sync", "--relay", "ws://127.0.0.1:9/elsewhere", "--status"]));
    let _ = s.session(&["sync", "--timeout", "1"]);

    assert!(set["sign_in"].is_null(), "{set}");
    assert!(set["signed_in_until"].is_null(), "{set}");
    assert!(token_bearers(&s).is_empty(), "a token was asked for");
}

#[test]
fn a_401_after_another_process_refreshed_takes_its_token_without_a_second_refresh() {
    let _env = env();
    let s = signed_in("sync-session-manufaktio-refreshed");
    let rejected = access_token(&s);
    let sign_in = SessionSignIn::in_folder(&s.folder());

    let first = sign_in
        .refreshed(s.host.as_ref(), "staging", &rejected)
        .unwrap();
    let second = sign_in
        .refreshed(s.host.as_ref(), "staging", &rejected)
        .unwrap();

    assert_ne!(first, rejected);
    assert_eq!(second, first, "the second process refreshed again");
    assert_eq!(s.fake.token_requests_of("refresh_token").len(), 1);
    assert_eq!(access_token(&s), first);
}
