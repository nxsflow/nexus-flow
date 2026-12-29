//! NXS-651: the commands that keep the session's database open to learn of changes, `nxs
//! needs-owner watch` and `nxs request watch`, sync as `nxs sync` does in a session signed in to
//! manufakt.io (RFC 0011, "Reaching manufakt.io's relay"; RFC 0014, "Learning of an answer without
//! polling"): through the stage's relay with a relay token from `relayApi.token`, never with the
//! bare relay URL, which the stage's relay turns away.
//!
//! The broker, the backend and the relay's gate are fakes (`common/manufaktio.rs`); every test of
//! this file holds [`env`] while it runs.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/session_sign_in.rs"]
mod session_sign_in;

use std::fs;
use std::time::{Duration, Instant};

use session_sign_in::{env, ok, Setup};

/// How long the command may take to reach the stage's relay.
const WITHIN: Duration = Duration::from_secs(20);

/// pm's session paired, added by the device into the repository's space and its coordination
/// space, signed in to the staging stage, and synced through the stage's relay, as
/// `session_end_manufaktio.rs` sets it up.
fn paired_and_signed_in(test: &str) -> Setup {
    let s = Setup::with_gate(test);
    let signed = ok(&s.device(&["sign-in", "--stage", "staging"]));
    assert_eq!(signed["account"], "kept", "{signed}");
    ok(&s.device(&["space", "create-coordination", "--name", "app"]));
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

/// The relay tokens asked for and the gate's targets so far.
fn so_far(s: &Setup) -> (usize, usize) {
    let tokens = s
        .fake
        .methods()
        .iter()
        .filter(|m| *m == "relayApi.token")
        .count();
    (tokens, s.gate.as_ref().unwrap().targets().len())
}

/// Whether, since `before`, `relayApi.token` was called and the gate reached, every time with a
/// relay token, within [`WITHIN`].
fn reached_with_a_token(s: &Setup, before: (usize, usize)) -> Result<(), String> {
    let deadline = Instant::now() + WITHIN;
    loop {
        let (tokens, reached) = so_far(s);
        let targets = s.gate.as_ref().unwrap().targets()[before.1..].to_vec();
        if tokens > before.0 && reached > before.1 {
            return match targets
                .iter()
                .all(|t| t.starts_with("/?access_token=relay"))
            {
                true => Ok(()),
                false => Err(format!(
                    "the gate was reached without a relay token: {targets:?}"
                )),
            };
        }
        if Instant::now() > deadline {
            return Err(format!(
                "relay tokens asked for since: {}; the gate's targets since: {targets:?}",
                tokens - before.0
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Runs the watch `args` as the session on a thread of its own, which keeps running, and checks
/// that it reaches the stage's relay with a relay token.
fn a_watch_reaches_the_relay_with_a_token(test: &str, args: &'static [&'static str]) {
    let s = paired_and_signed_in(test);
    let before = so_far(&s);
    let (host, base, repo, session) = (
        s.host.clone(),
        s.base.clone(),
        s.repo.clone(),
        s.session.clone(),
    );
    let started = Instant::now();
    let watch =
        std::thread::spawn(move || session_sign_in::run(&host, &base, &repo, Some(&session), args));
    let reached = reached_with_a_token(&s, before);
    if watch.is_finished() {
        let out = watch.join().unwrap();
        assert!(
            reached.is_ok(),
            "the watch ended after {:?} without reaching the relay with a token ({}): {} {}",
            started.elapsed(),
            reached.unwrap_err(),
            common::stdout(&out),
            common::stderr(&out)
        );
    } else {
        reached.unwrap();
    }
}

#[test]
fn needs_owner_watch_syncs_through_the_stage_s_relay_with_a_relay_token() {
    let _env = env();
    a_watch_reaches_the_relay_with_a_token(
        "watch-session-manufaktio-board",
        &["needs-owner", "watch"],
    );
}

#[test]
fn request_watch_syncs_through_the_stage_s_relay_with_a_relay_token() {
    let _env = env();
    a_watch_reaches_the_relay_with_a_token(
        "watch-session-manufaktio-request",
        &["request", "watch"],
    );
}
