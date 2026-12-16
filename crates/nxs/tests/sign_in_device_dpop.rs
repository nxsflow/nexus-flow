//! A session's device-code sign-in bound to a key of the session (RFC 0012, "Long-running
//! sessions"; NXS-539; central-infra's CEN-99): `nxs sign-in --device` draws an ES256 key pair and
//! keeps its private key in `sign-in.key` beside `sign-in.keys`, readable by the session's user
//! alone, and never prints it. `--wait` sends a DPoP proof (RFC 9449) of that key on every poll of
//! the token endpoint, and every refresh sends one of the same key, so the broker binds the grant's
//! refresh token to the key and lets it run 7 days of no use and 30 days in all. `signed_in_until`
//! reads 7 days after the confirmation, and each refresh moves it to 7 days after the refresh,
//! never past 30 days after the confirmation.
//!
//! A key that is missing, unreadable or another than the sign-in's fails as `sign_in_required`,
//! without a request to the broker. A session signed in before the key, whose `sign-in.keys`
//! names none, refreshes without a proof until its grant ends.
//!
//! The broker is a fake (`common/manufaktio.rs`) that checks each proof's shape and signature and
//! enforces the binding; every test of this file holds [`env`] while it runs.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/session_sign_in.rs"]
mod session_sign_in;

use std::collections::BTreeSet;
use std::fs;
use std::time::Duration;

use common::stdout;
use manufaktio::check_proof;
use nxs::manufaktio::session::SessionSignIn;
use nxs::manufaktio::tokens::CallError;
use session_sign_in::{env, error, ok, rfc3339, Setup};

const DEVICE_CODE: &str = "urn:ietf:params:oauth:grant-type:device_code";
const DAY: u64 = 24 * 60 * 60;

fn key_file(s: &Setup) -> std::path::PathBuf {
    s.folder().join("sign-in.key")
}

/// A session signed in to the staging stage; the time the person confirmed.
fn signed_in(s: &Setup) -> u64 {
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    ok(&s.session(&["sign-in", "--device", "--wait"]));
    s.host.now_secs()
}

/// Lets the access token run out, and asks the session's sign-in for a token, which refreshes.
fn refresh(s: &Setup) -> Result<String, CallError> {
    s.host.advance(Duration::from_secs(600));
    SessionSignIn::in_folder(&s.folder()).access_token(s.host.as_ref())
}

#[test]
fn device_draws_a_key_pair_into_sign_in_key_readable_by_the_session_alone() {
    let _env = env();
    let s = Setup::new("dpop-key-file");

    let out = s.session(&["sign-in", "--device", "--stage", "staging"]);

    ok(&out);
    let key = fs::read_to_string(key_file(&s)).expect("sign-in.key");
    assert!(!key.trim().is_empty());
    assert!(!stdout(&out).contains(key.trim()), "the key was printed");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(key_file(&s)).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{mode:o}");
    }
    let keys = fs::read_to_string(s.sign_in_keys()).unwrap();
    assert!(!keys.contains(key.trim()), "the key is in sign-in.keys");
}

#[test]
fn a_second_device_code_draws_a_new_key() {
    let _env = env();
    let s = Setup::new("dpop-key-again");

    ok(&s.session(&["sign-in", "--device"]));
    let first = fs::read_to_string(key_file(&s)).unwrap();
    ok(&s.session(&["sign-in", "--device"]));
    let second = fs::read_to_string(key_file(&s)).unwrap();

    assert_ne!(first, second);
}

#[test]
fn wait_sends_a_proof_of_the_session_s_key_on_every_poll() {
    let _env = env();
    let s = Setup::new("dpop-wait-proof");
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    s.fake.state.lock().unwrap().device_answers = ["authorization_pending"].into();

    let printed = ok(&s.session(&["sign-in", "--device", "--wait"]));

    let proofs = s.fake.proofs_of(DEVICE_CODE);
    assert_eq!(proofs.len(), 2);
    let htu = s.fake.token_endpoint();
    let checked: Vec<_> = proofs
        .iter()
        .map(|p| check_proof(p.as_deref().expect("a DPoP header"), &htu).unwrap())
        .collect();
    let thumbprints: BTreeSet<_> = checked.iter().map(|p| p.jkt.clone()).collect();
    assert_eq!(thumbprints.len(), 1, "the polls used different keys");
    let ids: BTreeSet<_> = checked
        .iter()
        .map(|p| p.claims["jti"].to_string())
        .collect();
    assert_eq!(ids.len(), 2, "a jti was used twice");
    let confirmed = s.host.now_secs();
    assert_eq!(checked[1].claims["iat"], confirmed);
    assert_eq!(checked[0].claims["iat"], confirmed - 5);
    assert_eq!(printed["signed_in_until"], rfc3339(confirmed + 7 * DAY));
    let status = ok(&s.session(&["sync", "--status"]));
    assert_eq!(status["signed_in_until"], rfc3339(confirmed + 7 * DAY));
}

#[test]
fn every_refresh_sends_a_proof_of_the_same_key_and_moves_signed_in_until() {
    let _env = env();
    let s = Setup::new("dpop-refresh");
    let confirmed = signed_in(&s);
    let bound = check_proof(
        s.fake.proofs_of(DEVICE_CODE)[0].as_deref().unwrap(),
        &s.fake.token_endpoint(),
    )
    .unwrap()
    .jkt;

    s.host.advance(Duration::from_secs(3 * DAY));
    refresh(&s).expect("the first refresh");
    let first = ok(&s.session(&["sync", "--status"]));
    s.host.advance(Duration::from_secs(23 * DAY));
    refresh(&s).expect("the second refresh");
    let second = ok(&s.session(&["sync", "--status"]));

    let proofs = s.fake.proofs_of("refresh_token");
    assert_eq!(proofs.len(), 2);
    for proof in &proofs {
        let proof = check_proof(
            proof.as_deref().expect("a DPoP header"),
            &s.fake.token_endpoint(),
        );
        assert_eq!(proof.unwrap().jkt, bound);
    }
    let first_refresh = confirmed + 3 * DAY + 600;
    assert_eq!(first["signed_in_until"], rfc3339(first_refresh + 7 * DAY));
    assert_eq!(second["signed_in_until"], rfc3339(confirmed + 30 * DAY));
}

#[test]
fn a_missing_key_fails_the_wait_with_sign_in_required_without_polling() {
    let _env = env();
    let s = Setup::new("dpop-wait-no-key");
    ok(&s.session(&["sign-in", "--device"]));
    fs::remove_file(key_file(&s)).unwrap();

    let err = error(&s.session(&["sign-in", "--device", "--wait"]));

    assert_eq!(err["kind"], "sign_in_required", "{err}");
    assert!(
        err["msg"].as_str().unwrap().contains("sign-in.key"),
        "{err}"
    );
    assert!(s.fake.token_requests_of(DEVICE_CODE).is_empty());
}

#[test]
fn a_missing_or_unreadable_key_fails_the_refresh_with_sign_in_required() {
    let _env = env();
    let s = Setup::new("dpop-refresh-no-key");
    signed_in(&s);

    fs::remove_file(key_file(&s)).unwrap();
    let missing = refresh(&s);
    fs::write(key_file(&s), "not a key").unwrap();
    let unreadable = refresh(&s);

    for result in [missing, unreadable] {
        match result {
            Err(CallError::SignInRequired(why)) => assert!(why.contains("sign-in.key"), "{why}"),
            other => panic!("{other:?}"),
        }
    }
    assert!(s.fake.token_requests_of("refresh_token").is_empty());
}

#[test]
fn another_key_than_the_sign_in_s_fails_the_refresh_with_sign_in_required() {
    let _env = env();
    let s = Setup::new("dpop-refresh-other-key");
    signed_in(&s);
    let own = fs::read_to_string(key_file(&s)).unwrap();
    let other = Setup::new("dpop-refresh-other-key-2");
    ok(&other.session(&["sign-in", "--device"]));
    let foreign = fs::read_to_string(key_file(&other)).unwrap();
    assert_ne!(own, foreign);
    drop(other);
    fs::write(key_file(&s), foreign).unwrap();

    let result = refresh(&s);

    assert!(
        matches!(result, Err(CallError::SignInRequired(_))),
        "{result:?}"
    );
    assert!(s.fake.token_requests_of("refresh_token").is_empty());
}

#[test]
fn a_session_signed_in_before_the_key_refreshes_without_a_proof() {
    let _env = env();
    let s = Setup::new("dpop-old-session");
    signed_in(&s);
    let until = ok(&s.session(&["sync", "--status"]))["signed_in_until"].clone();
    let mut keys: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(s.sign_in_keys()).unwrap()).unwrap();
    let file = keys.as_object_mut().unwrap();
    file.retain(|name, _| {
        [
            "state",
            "stage",
            "refresh_token",
            "access_token",
            "access_expires_at",
        ]
        .contains(&name.as_str())
    });
    fs::write(s.sign_in_keys(), keys.to_string()).unwrap();
    fs::remove_file(key_file(&s)).unwrap();
    s.fake.state.lock().unwrap().unbind_all();

    refresh(&s).expect("the refresh of an old sign-in");

    assert_eq!(s.fake.proofs_of("refresh_token"), vec![None]);
    let status = ok(&s.session(&["sync", "--status"]));
    assert_eq!(status["signed_in_until"], until);
}
