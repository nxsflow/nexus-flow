//! `nxs sign-in --device [--stage prod|staging]` as a session (RFC 0011, "Signing in with a
//! device code"; NXS-457): run as the session `NXS_SESSION` names, it asks central-infra's broker
//! for a device code as its client `nexus-flow-agent`, with the scope `app:api`, the stage's API
//! as `resource` and the session's name `nxs session <role>[ <ticket>] on <host>`, and prints
//! `{stage, session, state: "waiting", user_code, verification_uri, verification_uri_complete,
//! expires_at}` at once. The device code goes into `sessions/<id>/sign-in.keys`, readable by the
//! session's user alone, and never to stdout.
//!
//! Without a session it refuses with `validation`, and a session whose `member.toml` names a
//! relay other than the stage's with `conflict`; neither reaches the broker.
//!
//! `nxs sign-in --device --wait [--timeout <seconds>]` polls the token endpoint with the device
//! code as `nexus-flow-agent` every `interval` seconds (5), five seconds slower after each
//! `slow_down`, until the person confirms. It then keeps the refresh and access token in
//! `sign-in.keys`, asks the backend for the person's account identity, records the stage and
//! `signed_in_until` in the session's `member.toml`, sets the session's relay to the stage's, and
//! prints `{stage, session, state: "signed_in", signed_in_until, account_identity}`. The broker's
//! `access_denied` is `sign_in_denied`, `expired_token`, a code that ended by the session's clock
//! or no code at all `sign_in_expired`, and `invalid_grant` `forbidden`; a `--timeout` that runs
//! out is `timeout` and keeps the code. `nxs sync --status` as the session reports
//! `signed_in_until`.
//!
//! The broker and the backend are fakes (`common/manufaktio.rs`). The commands that run as the
//! session read `NXS_SESSION` and `NXS_DATA_DIR` from the process's environment, so every test of
//! this file holds [`ENV`] while it runs.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use common::{json, options, scratch, stderr, stdout};
use manufaktio::{FakeHost, Known, Manufaktio};
use nxs::Outcome;

/// Serializes the tests of this file, which set the process's environment.
static ENV: Mutex<()> = Mutex::new(());

fn env() -> MutexGuard<'static, ()> {
    ENV.lock().unwrap_or_else(|e| e.into_inner())
}

/// A repository with pm's session started for pairing, and a fake manufakt.io.
struct Setup {
    base: PathBuf,
    repo: PathBuf,
    session: String,
    fake: Manufaktio,
    host: Arc<FakeHost>,
}

impl Setup {
    fn new(test: &str) -> Setup {
        let base = scratch(test);
        let repo = base.join("repo");
        assert_eq!(common::nxs(&base, &repo, &["init"]).code, 0);
        let fake = Manufaktio::start(Known::Unknown);
        let host = FakeHost::on(&fake);
        let pairing = ["session", "start", "--role", "pm", "--pairing"];
        let started = ok(&run(&host, &base, &repo, None, &pairing));
        let session = started["session"].as_str().unwrap().to_owned();
        Setup {
            base,
            repo,
            session,
            fake,
            host,
        }
    }

    /// Runs `nxs <args>` as the session.
    fn session(&self, args: &[&str]) -> Outcome {
        run(
            &self.host,
            &self.base,
            &self.repo,
            Some(&self.session),
            args,
        )
    }

    /// Runs `nxs <args>` as the device.
    fn device(&self, args: &[&str]) -> Outcome {
        run(&self.host, &self.base, &self.repo, None, args)
    }

    fn folder(&self) -> PathBuf {
        self.base.join("data/sessions").join(&self.session)
    }

    fn sign_in_keys(&self) -> PathBuf {
        self.folder().join("sign-in.keys")
    }

    fn member_toml(&self) -> String {
        fs::read_to_string(self.folder().join("member.toml")).unwrap_or_default()
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// Runs `nxs <args>` in `dir` with `host` and the data directory `base/data`, as `session` when
/// one is given.
fn run(
    host: &Arc<FakeHost>,
    base: &Path,
    dir: &Path,
    session: Option<&str>,
    args: &[&str],
) -> Outcome {
    let data = base.join("data");
    std::env::set_var("NXS_DATA_DIR", &data);
    match session {
        Some(session) => std::env::set_var("NXS_SESSION", session),
        None => std::env::remove_var("NXS_SESSION"),
    }
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    let host: Arc<dyn nxs::manufaktio::Host> = host.clone();
    let out = nxs::run_hosted(host, argv, dir, || Ok(options(&data)));
    std::env::remove_var("NXS_SESSION");
    std::env::remove_var("NXS_DATA_DIR");
    out
}

fn ok(out: &Outcome) -> serde_json::Value {
    assert_eq!(out.code, 0, "{} {}", stdout(out), stderr(out));
    json(out)
}

fn error(out: &Outcome) -> serde_json::Value {
    assert_eq!(out.code, 1, "{} {}", stdout(out), stderr(out));
    json(out)["error"].clone()
}

#[test]
fn device_asks_for_a_code_as_nexus_flow_agent_and_prints_it_without_the_device_code() {
    let _env = env();
    let s = Setup::new("sign-in-device-code");

    let out = s.session(&["sign-in", "--device", "--stage", "staging"]);

    let printed = ok(&out);
    let state = s.fake.state.lock().unwrap();
    assert_eq!(state.device_requests.len(), 1);
    let request = &state.device_requests[0];
    assert_eq!(request["client_id"], "nexus-flow-agent");
    assert_eq!(request["scope"], "app:api");
    assert_eq!(request["resource"], "https://app.staging.example/api");
    assert_eq!(request["session_name"], "nxs session pm on runner-7f3a");
    assert!(state.authorize.is_empty(), "no browser sign-in");
    drop(state);
    assert_eq!(printed["stage"], "staging");
    assert_eq!(printed["session"], s.session.as_str());
    assert_eq!(printed["state"], "waiting");
    let user_code = printed["user_code"].as_str().unwrap();
    assert!(user_code.starts_with("ABCD-EFG"), "{printed}");
    let verification = printed["verification_uri"].as_str().unwrap();
    assert!(verification.ends_with("/oidc/device"), "{printed}");
    assert_eq!(
        printed["verification_uri_complete"],
        format!("{verification}?user_code={user_code}")
    );
    let expected_end = rfc3339(s.host.now_secs() + 600);
    assert_eq!(printed["expires_at"], expected_end.as_str());
    let text = stdout(&out);
    let at = |key: &str| text.find(&format!("\"{key}\":")).expect(key);
    assert!(
        at("stage") < at("session")
            && at("session") < at("state")
            && at("state") < at("user_code")
            && at("user_code") < at("verification_uri")
            && at("verification_uri") < at("verification_uri_complete")
            && at("verification_uri_complete") < at("expires_at"),
        "{text}"
    );
    let device_code = s.fake.state.lock().unwrap().device_codes_given();
    assert!(
        !text.contains(&format!("\"{device_code}\"")),
        "the device code was printed: {text}"
    );
    let keys = fs::read_to_string(s.sign_in_keys()).expect("sign-in.keys");
    assert!(keys.contains(&device_code), "{keys}");
    assert!(s.folder().join("sign-in.lock").is_file());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(s.sign_in_keys()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{mode:o}");
    }
}

#[test]
fn a_second_device_code_replaces_the_one_that_waits_and_prod_is_the_default_stage() {
    let _env = env();
    let s = Setup::new("sign-in-device-again");

    let first = ok(&s.session(&["sign-in", "--device"]));
    let first_keys = fs::read_to_string(s.sign_in_keys()).unwrap();
    let second = ok(&s.session(&["sign-in", "--device"]));
    let second_keys = fs::read_to_string(s.sign_in_keys()).unwrap();

    assert_eq!(first["stage"], "prod");
    assert_eq!(
        s.fake.state.lock().unwrap().device_requests[1]["resource"],
        "https://app.prod.example/api"
    );
    assert_ne!(first["user_code"], second["user_code"]);
    assert_ne!(first_keys, second_keys);
}

#[test]
fn device_without_a_session_is_refused_with_validation() {
    let _env = env();
    let s = Setup::new("sign-in-device-no-session");

    let err = error(&s.device(&["sign-in", "--device"]));

    assert_eq!(err["kind"], "validation");
    let msg = err["msg"].as_str().unwrap();
    assert!(
        msg.contains("nxs sign-in") && msg.contains("browser"),
        "{msg}"
    );
    assert!(s.fake.state.lock().unwrap().device_requests.is_empty());
}

#[test]
fn device_is_refused_with_conflict_while_another_relay_is_set() {
    let _env = env();
    let s = Setup::new("sign-in-device-conflict");
    ok(&s.session(&[
        "sync",
        "--relay",
        "wss://relay.example.org/team",
        "--status",
    ]));

    let err = error(&s.session(&["sign-in", "--device", "--stage", "staging"]));

    assert_eq!(err["kind"], "conflict");
    assert!(
        err["msg"]
            .as_str()
            .unwrap()
            .contains("wss://relay.example.org/team"),
        "{err}"
    );
    assert!(s.fake.state.lock().unwrap().device_requests.is_empty());
    assert!(!s.sign_in_keys().exists());
}

#[test]
fn device_refuses_a_stage_nxs_does_not_know() {
    let _env = env();
    let s = Setup::new("sign-in-device-stage");

    let err = error(&s.session(&["sign-in", "--device", "--stage", "dev"]));

    assert_eq!(err["kind"], "validation");
    assert!(s.fake.state.lock().unwrap().device_requests.is_empty());
}

#[test]
fn wait_polls_until_the_person_confirms_slows_down_and_keeps_the_tokens() {
    let _env = env();
    let s = Setup::new("sign-in-wait");
    let identity = "ab".repeat(32);
    s.fake.state.lock().unwrap().known = Known::Identity(identity.clone());
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    let device_code = s.fake.state.lock().unwrap().device_codes_given();
    s.fake.state.lock().unwrap().device_answers = [
        "authorization_pending",
        "slow_down",
        "authorization_pending",
    ]
    .into();
    let before = s.host.now_secs();

    let out = s.session(&["sign-in", "--device", "--wait"]);

    let printed = ok(&out);
    assert_eq!(s.host.slept(), vec![5, 5, 10, 10]);
    let polls = s
        .fake
        .token_requests_of("urn:ietf:params:oauth:grant-type:device_code");
    assert_eq!(polls.len(), 4);
    for poll in &polls {
        assert_eq!(poll["client_id"], "nexus-flow-agent");
        assert_eq!(poll["device_code"], device_code);
    }
    let confirmed = before + 30;
    assert_eq!(
        printed,
        serde_json::json!({
            "stage": "staging",
            "session": s.session,
            "state": "signed_in",
            "signed_in_until": rfc3339(confirmed + 12 * 3600),
            "account_identity": identity,
        })
    );
    let text = stdout(&out);
    let at = |key: &str| text.find(&format!("\"{key}\":")).expect(key);
    assert!(
        at("stage") < at("session")
            && at("session") < at("state")
            && at("state") < at("signed_in_until")
            && at("signed_in_until") < at("account_identity"),
        "{text}"
    );
    let state = s.fake.state.lock().unwrap();
    let (method, bearer) = state.calls[0].clone();
    assert_eq!(method, "relayApi.accountIdentity");
    drop(state);
    assert!(!text.contains(&bearer), "the access token was printed");
    let keys = fs::read_to_string(s.sign_in_keys()).unwrap();
    assert!(keys.contains(&bearer), "{keys}");
    assert!(keys.contains("refresh"), "{keys}");
    assert!(!keys.contains(&device_code), "{keys}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(s.sign_in_keys()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{mode:o}");
    }
    let member = s.member_toml();
    assert!(member.contains("relay = \"ws://127.0.0.1:9/\""), "{member}");
    assert!(member.contains("[manufaktio]"), "{member}");
    assert!(member.contains("stage = \"staging\""), "{member}");
    assert!(
        member.contains(&format!("signed_in_until = {}", confirmed + 12 * 3600)),
        "{member}"
    );
    let status = ok(&s.session(&["sync", "--status"]));
    assert_eq!(
        status["signed_in_until"],
        rfc3339(confirmed + 12 * 3600).as_str()
    );
    let device = ok(&s.device(&["sync", "--status"]));
    assert!(device["signed_in_until"].is_null(), "{device}");
}

#[test]
fn wait_gives_a_null_identity_when_the_backend_knows_none_or_cannot_say() {
    let _env = env();
    let s = Setup::new("sign-in-wait-unknown");
    ok(&s.session(&["sign-in", "--device"]));
    let unknown = ok(&s.session(&["sign-in", "--device", "--wait"]));
    s.fake.state.lock().unwrap().known = Known::Broken;
    ok(&s.session(&["sign-in", "--device"]));
    let broken = ok(&s.session(&["sign-in", "--device", "--wait"]));

    assert!(unknown["account_identity"].is_null(), "{unknown}");
    assert!(broken["account_identity"].is_null(), "{broken}");
    assert_eq!(broken["state"], "signed_in");
}

#[test]
fn wait_reports_a_cancelled_sign_in_as_sign_in_denied_and_drops_the_code() {
    let _env = env();
    let s = Setup::new("sign-in-wait-denied");
    ok(&s.session(&["sign-in", "--device"]));
    s.fake.state.lock().unwrap().device_answers = ["access_denied"].into();

    let err = error(&s.session(&["sign-in", "--device", "--wait"]));

    assert_eq!(err["kind"], "sign_in_denied");
    assert!(!s.sign_in_keys().exists());
    assert!(!s.member_toml().contains("manufaktio"));
}

#[test]
fn wait_reports_an_ended_code_as_sign_in_expired() {
    let _env = env();
    let s = Setup::new("sign-in-wait-expired");
    ok(&s.session(&["sign-in", "--device"]));
    s.fake.state.lock().unwrap().device_answers = ["expired_token"].into();

    let err = error(&s.session(&["sign-in", "--device", "--wait"]));

    assert_eq!(err["kind"], "sign_in_expired");
    assert!(
        err["msg"]
            .as_str()
            .unwrap()
            .contains("nxs sign-in --device"),
        "{err}"
    );
    assert!(!s.sign_in_keys().exists());
}

#[test]
fn wait_stops_when_the_code_ends_by_the_session_clock() {
    let _env = env();
    let s = Setup::new("sign-in-wait-clock");
    s.fake.state.lock().unwrap().device_expires_in = 12;
    ok(&s.session(&["sign-in", "--device"]));
    s.fake.state.lock().unwrap().device_answers = ["authorization_pending"; 10].into();

    let err = error(&s.session(&["sign-in", "--device", "--wait"]));

    assert_eq!(err["kind"], "sign_in_expired");
    assert_eq!(s.host.slept(), vec![5, 5, 5]);
}

#[test]
fn wait_without_a_code_is_sign_in_expired() {
    let _env = env();
    let s = Setup::new("sign-in-wait-none");

    let err = error(&s.session(&["sign-in", "--device", "--wait"]));

    assert_eq!(err["kind"], "sign_in_expired");
    assert!(s
        .fake
        .token_requests_of("urn:ietf:params:oauth:grant-type:device_code")
        .is_empty());
}

#[test]
fn wait_reports_a_person_who_is_not_a_member_of_manufaktio_as_forbidden() {
    let _env = env();
    let s = Setup::new("sign-in-wait-forbidden");
    ok(&s.session(&["sign-in", "--device"]));
    s.fake.state.lock().unwrap().device_answers = ["invalid_grant"].into();

    let err = error(&s.session(&["sign-in", "--device", "--wait"]));

    assert_eq!(err["kind"], "forbidden");
    assert!(
        err["msg"].as_str().unwrap().contains("manufaktio:member"),
        "{err}"
    );
}

#[test]
fn a_timeout_that_runs_out_keeps_the_code_for_the_next_wait() {
    let _env = env();
    let s = Setup::new("sign-in-wait-timeout");
    ok(&s.session(&["sign-in", "--device"]));
    s.fake.state.lock().unwrap().device_answers = ["authorization_pending"; 3].into();

    let err = error(&s.session(&["sign-in", "--device", "--wait", "--timeout", "12"]));
    let kept = s.sign_in_keys().exists();
    let again = ok(&s.session(&["sign-in", "--device", "--wait"]));

    assert_eq!(err["kind"], "timeout");
    assert!(kept);
    assert_eq!(again["state"], "signed_in");
}

#[test]
fn wait_outside_a_session_is_refused_with_validation() {
    let _env = env();
    let s = Setup::new("sign-in-wait-no-session");

    let err = error(&s.device(&["sign-in", "--device", "--wait"]));

    assert_eq!(err["kind"], "validation");
}

/// `seconds` since the Unix epoch in RFC 3339 UTC, to the second.
fn rfc3339(seconds: u64) -> String {
    chrono::DateTime::from_timestamp(seconds as i64, 0)
        .unwrap()
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}
