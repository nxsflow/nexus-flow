//! `nxs session end` as a session signed in to manufakt.io (RFC 0011, "Reaching manufakt.io's
//! relay", "The lifetime of a session member"; NXS-404): the session leaves the spaces it holds
//! and waits until the stage's relay confirmed the leaving, reaching that relay through its relay
//! function with a relay token, as `nxs sync` does, instead of waiting out `--timeout`.
//!
//! pm's session pairs into the device's account, the device adds it, and the session signs in
//! with a device code and syncs through the stage's relay, a gate in front of an admitting test
//! relay that lets a connection through only with a relay token the fake backend gave. The
//! broker, the backend and the gate are fakes (`common/manufaktio.rs`); every test of this file
//! holds [`env`] while it runs.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/session_sign_in.rs"]
mod session_sign_in;

use std::fs;

use common::{json, stdout};
use session_sign_in::{env, ok, Setup};

/// pm's session paired, added by the device, signed in to the staging stage, and synced through
/// the stage's relay, holding the repository's spaces.
fn paired_and_signed_in(test: &str) -> Setup {
    let s = Setup::with_gate(test);
    let signed = ok(&s.device(&["sign-in", "--stage", "staging"]));
    assert_eq!(signed["account"], "kept", "{signed}");
    ok(&s.device(&["sync", "--timeout", "30"]));
    fs::create_dir_all(s.repo.join("factory/roles")).unwrap();
    fs::write(s.repo.join("factory/roles/pm.md"), "# Role: pm\n").unwrap();
    let paired = ok(&s.device(&["member", "pair", &s.pairing_request]));
    let response = paired["response"].as_str().unwrap();
    let completed = ok(&s.session(&["session", "complete-pairing", response]));
    let invitation = completed["invitation"].as_str().unwrap();
    ok(&s.device(&["member", "add", invitation, "--role", "pm"]));
    ok(&s.device(&["sync", "--timeout", "30"]));
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    ok(&s.session(&["sign-in", "--device", "--wait"]));
    ok(&s.session(&["sync", "--timeout", "30"]));
    s
}

#[test]
fn a_signed_in_session_ends_through_the_stage_s_relay_with_a_relay_token() {
    let _env = env();
    let s = paired_and_signed_in("session-end-manufaktio");
    let tokens_before = s.fake.methods().len();

    let out = s.session(&["session", "end", "--timeout", "20"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(json(&out), serde_json::json!({ "session": s.session }));
    assert!(!s.folder().exists(), "the session's folder is still there");
    let methods = s.fake.methods();
    assert!(
        methods[tokens_before..].contains(&"relayApi.token".to_owned()),
        "session end asked for no relay token: {methods:?}"
    );
    let targets = s.gate.as_ref().unwrap().targets();
    assert!(
        targets
            .iter()
            .all(|t| t.starts_with("/?access_token=relay")),
        "{targets:?}"
    );
}
