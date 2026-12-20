//! `nxs sync` on manufakt.io's token-gated relay (RFC 0001, "Sync", **A token-gated relay.**,
//! **The backend's three calls.**, **When the sign-in lapses.**; NXS-403): on a device signed in
//! to a stage whose relay it syncs through, `nxs` gives the SDK a relay function that asks the
//! backend for a relay token (`relayApi.token`) before each connect and adds it to the relay URL
//! as `?access_token=`, and an admission function that asks `relayApi.admission`. The relay here
//! is NoCentralDB's test relay, which creates a space only for an admitted account, behind a gate
//! that lets a connection through only with a token the fake backend issued.
//!
//! When the backend refuses the token with 403, or the broker refuses the refresh token, `nxs sync`
//! fails at once with `sign_in_required`, and `nxs sync --status` then reports `sign_in:
//! "required"` without the network; the message names which cause ended the sync (NXS-503). A
//! key store that cannot be read is `no_key_store` instead, since signing in again cannot fix it.
//! A 503 is tried again by the SDK's backoff. A relay other than the stage's gets no token.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;

use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use common::{json, options, scratch, stdout};
use manufaktio::{FakeHost, Known, Manufaktio};
use nexus_flow_facade::testing::gate::Gate;
use nexus_flow_facade::testing::relay::Relay;
use nxs::manufaktio::tokens::Signed;
use nxs::manufaktio::SignInItem;
use nxs::Outcome;

/// Runs `nxs <args>` in `dir` with `host`, with the data directory `base/data`.
fn nxs(host: &Arc<FakeHost>, base: &Path, dir: &Path, args: &[&str]) -> Outcome {
    let data = base.join("data");
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    let host: Arc<dyn nxs::manufaktio::Host> = host.clone();
    nxs::run_hosted(host, argv, dir, || Ok(options(&data)))
}

/// The message of the error `out` printed.
fn message(out: &Outcome) -> String {
    json(out)["error"]["msg"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

/// A repository with its space, on a device signed in to the fake's staging stage, whose relay
/// is the gate in front of an admitting test relay.
struct SignedRepo {
    base: PathBuf,
    repo: PathBuf,
    fake: Manufaktio,
    host: Arc<FakeHost>,
    gate: Arc<Gate>,
    _relay: Arc<Relay>,
}

fn signed_in(test: &str) -> SignedRepo {
    let base = scratch(test);
    let repo = base.join("repo");
    let relay = Arc::new(Relay::admitting());
    let gate = Arc::new(Gate::start(&relay.url()));
    let fake = Manufaktio::with_gate(Known::Unknown, Arc::clone(&gate), Arc::clone(&relay));
    let host = FakeHost::on(&fake);
    let init = nxs(&host, &base, &repo, &["init"]);
    assert_eq!(init.code, 0, "{}", stdout(&init));
    let out = nxs(&host, &base, &repo, &["sign-in", "--stage", "staging"]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(json(&out)["account"], "kept");
    SignedRepo {
        base,
        repo,
        fake,
        host,
        gate,
        _relay: relay,
    }
}

#[test]
fn sync_gets_relay_tokens_from_the_backend_and_syncs_through_the_token_gated_relay() {
    let s = signed_in("sync-manufaktio");

    let out = nxs(&s.host, &s.base, &s.repo, &["sync", "--timeout", "30"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(json(&out)["unconfirmed"], 0);
    assert_eq!(json(&out)["sign_in"], "signed_in");
    let methods = s.fake.methods();
    assert!(
        methods.contains(&"relayApi.token".to_owned()),
        "{methods:?}"
    );
    assert!(
        methods.contains(&"relayApi.admission".to_owned()),
        "{methods:?}"
    );
    let targets = s.gate.targets();
    assert!(!targets.is_empty());
    assert!(
        targets
            .iter()
            .all(|t| t.starts_with("/?access_token=relay")),
        "{targets:?}"
    );
    fs::remove_dir_all(&s.base).unwrap();
}

/// NXS-549: a plain sync on a device signed in to a stage, with no relay of its own, reports the
/// stage's relay, as `--status` does, and not island mode.
#[test]
fn a_sync_on_a_device_signed_in_to_a_stage_reports_the_stage_s_relay_not_island() {
    let s = signed_in("sync-manufaktio-relay");

    let out = nxs(&s.host, &s.base, &s.repo, &["sync", "--timeout", "30"]);
    let md = nxs(
        &s.host,
        &s.base,
        &s.repo,
        &["sync", "--timeout", "30", "--md"],
    );

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(json(&out)["relay"], s.gate.url());
    assert_eq!(md.code, 0, "{}", stdout(&md));
    let md = stdout(&md);
    assert!(
        md.contains(&format!("- relay `{}`\n", s.gate.url())),
        "{md}"
    );
    assert!(!md.contains("island"), "{md}");
    fs::remove_dir_all(&s.base).unwrap();
}

#[test]
fn relay_api_admission_sends_its_argument_as_the_positional_argument_list() {
    // NXS-506: manufakt.io's backend reads `params` as the argument list, so
    // `relayApi.admission({identity})` goes on the wire as `"params":[{"identity":"<hex>"}]`, and
    // a call with no argument (`relayApi.token`) sends no `params`.
    let s = signed_in("sync-manufaktio-admission-params");

    let out = nxs(&s.host, &s.base, &s.repo, &["sync", "--timeout", "30"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let requests = s.fake.state.lock().unwrap().requests.clone();
    let admission = requests
        .iter()
        .find(|r| r["method"] == "relayApi.admission")
        .expect("a relayApi.admission call");
    let identity = admission["params"][0]["identity"]
        .as_str()
        .unwrap_or_default();
    assert!(
        identity.len() == 64
            && identity
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "the identity is 64 lowercase hex digits"
    );
    assert_eq!(
        *admission,
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "relayApi.admission",
            "params": [{"identity": identity}],
        })
    );
    let token = requests
        .iter()
        .find(|r| r["method"] == "relayApi.token")
        .expect("a relayApi.token call");
    assert_eq!(
        *token,
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "relayApi.token"})
    );
    fs::remove_dir_all(&s.base).unwrap();
}

#[test]
fn a_relay_token_the_backend_refuses_with_403_fails_the_sync_at_once_with_sign_in_required() {
    let s = signed_in("sync-manufaktio-403");
    s.fake.state.lock().unwrap().token_status = Some(403);
    let started = Instant::now();

    let out = nxs(&s.host, &s.base, &s.repo, &["sync", "--timeout", "60"]);

    assert_ne!(out.code, 0);
    assert_eq!(
        json(&out)["error"]["kind"],
        "sign_in_required",
        "{}",
        stdout(&out)
    );
    assert!(stdout(&out).contains("nxs sign-in"), "{}", stdout(&out));
    // NXS-503: the message names the cause, the status and the method that answered it.
    assert_eq!(
        message(&out),
        "the sign-in to the relay's backend is gone (manufakt.io's backend answered 403 \
         RelayTokenRefused to relayApi.token), so no relay token can be had: run nxs sign-in again, \
         or run nxs sync in a terminal to sign in there"
    );
    assert!(started.elapsed() < Duration::from_secs(30));
    let status = nxs(&s.host, &s.base, &s.repo, &["sync", "--status"]);
    assert_eq!(json(&status)["sign_in"], "required");
    fs::remove_dir_all(&s.base).unwrap();
}

#[test]
fn an_admission_refused_for_another_account_of_the_person_says_to_run_sign_in() {
    let s = signed_in("sync-manufaktio-409");
    s.fake.state.lock().unwrap().admission_error = Some((409, "RelayAdmissionOtherIdentity"));

    let out = nxs(&s.host, &s.base, &s.repo, &["sync", "--timeout", "30"]);

    assert_ne!(out.code, 0);
    assert_eq!(json(&out)["error"]["kind"], "refused", "{}", stdout(&out));
    assert!(s.fake.methods().contains(&"relayApi.admission".to_owned()));
    let msg = json(&out)["error"]["msg"].as_str().unwrap().to_owned();
    assert!(msg.contains("run nxs sign-in"), "{msg}");
    fs::remove_dir_all(&s.base).unwrap();
}

#[test]
fn an_admission_the_backend_could_not_give_does_not_send_the_person_to_sign_in() {
    let s = signed_in("sync-manufaktio-refused");
    s.fake.state.lock().unwrap().admission_error = Some((503, "Unavailable"));

    let out = nxs(&s.host, &s.base, &s.repo, &["sync", "--timeout", "30"]);

    assert_eq!(json(&out)["error"]["kind"], "refused", "{}", stdout(&out));
    let msg = json(&out)["error"]["msg"].as_str().unwrap().to_owned();
    assert!(!msg.contains("nxs sign-in"), "{msg}");
    // NXS-502: the SDK's reason for the refusal, and what it means, are in the message.
    assert!(
        msg.contains("first with admission_failed (no admission could be had for the new space)"),
        "{msg}"
    );
    // NXS-502: the outcome of nxs's own relayApi.admission call is in the message, and recorded
    // for `--status`, with no identity and no admission text.
    assert!(
        msg.contains("relayApi.admission answered 503 Unavailable"),
        "{msg}"
    );
    let status = nxs(&s.host, &s.base, &s.repo, &["sync", "--status"]);
    assert_eq!(json(&status)["refused"][0]["code"], "admission_failed");
    assert!(
        json(&status).get("admission").is_none(),
        "no new key in the JSON (NXS-394): {}",
        stdout(&status)
    );
    let md = nxs(&s.host, &s.base, &s.repo, &["sync", "--status", "--md"]);
    assert!(
        stdout(&md).contains("- manufakt.io's relayApi.admission last answered 503 Unavailable\n"),
        "{}",
        stdout(&md)
    );
    fs::remove_dir_all(&s.base).unwrap();
}

#[test]
fn an_admission_text_that_is_no_admission_says_so_in_the_message() {
    let s = signed_in("sync-manufaktio-invalid");
    s.fake.state.lock().unwrap().admission_text = Some("not an admission");

    let out = nxs(&s.host, &s.base, &s.repo, &["sync", "--timeout", "30"]);

    assert_eq!(json(&out)["error"]["kind"], "refused", "{}", stdout(&out));
    let msg = message(&out);
    assert!(
        msg.contains(
            "first with admission_invalid (the admission had for the new space is no admission)"
        ),
        "{msg}"
    );
    assert!(!msg.contains("not an admission"), "{msg}");
    fs::remove_dir_all(&s.base).unwrap();
}

#[test]
fn a_space_not_admitted_is_admitted_by_the_next_sync_once_the_backend_gives_an_admission() {
    let s = signed_in("sync-manufaktio-heal");
    s.fake.state.lock().unwrap().admission_error = Some((503, "Unavailable"));
    let out = nxs(&s.host, &s.base, &s.repo, &["sync", "--timeout", "30"]);
    assert_eq!(json(&out)["error"]["kind"], "refused", "{}", stdout(&out));
    s.fake.state.lock().unwrap().admission_error = None;

    let out = nxs(&s.host, &s.base, &s.repo, &["sync", "--timeout", "30"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(json(&out)["unconfirmed"], 0);
    assert_eq!(json(&out)["refused"], serde_json::json!([]));
    let md = nxs(&s.host, &s.base, &s.repo, &["sync", "--status", "--md"]);
    assert!(
        stdout(&md).contains("- manufakt.io's relayApi.admission last gave an admission\n"),
        "{}",
        stdout(&md)
    );
    let settings = fs::read_to_string(s.base.join("data").join("device.toml")).unwrap();
    assert!(!settings.contains("admission"), "{settings}");
    let admission = fs::read_to_string(s.base.join("data").join("admission.toml")).unwrap();
    assert!(admission.contains("outcome = \"issued\""), "{admission}");
    assert!(!admission.contains("ncdb-admit"), "{admission}");
    fs::remove_dir_all(&s.base).unwrap();
}

#[test]
fn a_refresh_token_the_broker_refuses_fails_the_sync_with_sign_in_required() {
    let s = signed_in("sync-manufaktio-refresh");
    s.fake.state.lock().unwrap().refuse_refresh = true;

    let out = nxs(&s.host, &s.base, &s.repo, &["sync", "--timeout", "60"]);

    assert_eq!(
        json(&out)["error"]["kind"],
        "sign_in_required",
        "{}",
        stdout(&out)
    );
    // NXS-503: the message names the broker's refusal and its reason.
    let msg = message(&out);
    assert!(
        msg.contains("the broker refused") && msg.contains("invalid_grant"),
        "{msg}"
    );
    let status = nxs(&s.host, &s.base, &s.repo, &["sync", "--status"]);
    assert_eq!(json(&status)["sign_in"], "required");
    fs::remove_dir_all(&s.base).unwrap();
}

/// NXS-503: a backend that answers `relayApi.token` with 401 again after the access token was
/// renewed fails the sync with `sign_in_required`, whose message names the second 401.
#[test]
fn a_second_401_after_a_renewal_names_the_status_and_the_method() {
    let s = signed_in("sync-manufaktio-401-twice");
    s.fake.state.lock().unwrap().token_status = Some(401);

    let out = nxs(&s.host, &s.base, &s.repo, &["sync", "--timeout", "60"]);

    assert_eq!(
        json(&out)["error"]["kind"],
        "sign_in_required",
        "{}",
        stdout(&out)
    );
    let msg = message(&out);
    assert!(
        msg.contains("401") && msg.contains("relayApi.token") && msg.contains("renewed"),
        "{msg}"
    );
    assert!(msg.contains("run nxs sign-in again"), "{msg}");
    fs::remove_dir_all(&s.base).unwrap();
}

/// NXS-503: a device whose key store holds no refresh token for the stage fails the sync with
/// `sign_in_required`, whose message names the stage it is not signed in to.
#[test]
fn no_refresh_token_for_the_stage_names_the_stage() {
    let s = signed_in("sync-manufaktio-no-refresh-token");
    s.host.keys.lock().unwrap().clear();

    let out = nxs(&s.host, &s.base, &s.repo, &["sync", "--timeout", "60"]);

    assert_eq!(
        json(&out)["error"]["kind"],
        "sign_in_required",
        "{}",
        stdout(&out)
    );
    let msg = message(&out);
    assert!(
        msg.contains("not signed in to manufakt.io's staging stage"),
        "{msg}"
    );
    fs::remove_dir_all(&s.base).unwrap();
}

/// NXS-503: a key store that cannot be read is not a lapsed sign-in, since signing in again
/// cannot fix it: the sync fails at once with `no_key_store`, whose message carries the key
/// store's reason, and the sign-in is not recorded as required.
#[test]
fn a_key_store_that_cannot_be_read_fails_the_sync_with_no_key_store_not_sign_in_required() {
    let s = signed_in("sync-manufaktio-key-store");
    s.host.no_key_store.store(true, Ordering::SeqCst);
    let started = Instant::now();

    let out = nxs(&s.host, &s.base, &s.repo, &["sync", "--timeout", "60"]);

    assert_eq!(
        json(&out)["error"]["kind"],
        "no_key_store",
        "{}",
        stdout(&out)
    );
    assert_eq!(
        message(&out),
        "the platform's key store, where nxs keeps the sign-in's refresh token, cannot be reached: \
         no key store in this test, so no relay token can be had"
    );
    assert!(started.elapsed() < Duration::from_secs(30));
    let status = nxs(&s.host, &s.base, &s.repo, &["sync", "--status"]);
    assert_eq!(json(&status)["sign_in"], "signed_in");
    fs::remove_dir_all(&s.base).unwrap();
}

/// NXS-576: a key store that holds the refresh token but refuses it to this build fails the sync
/// with `key_store_access_denied`, which names the item, and the sign-in is not recorded as
/// required.
#[test]
fn a_key_store_that_refuses_the_refresh_token_fails_the_sync_with_key_store_access_denied() {
    let s = signed_in("sync-manufaktio-key-store-refused");
    s.host.refuses_key_store.store(true, Ordering::SeqCst);

    let out = nxs(&s.host, &s.base, &s.repo, &["sync", "--timeout", "60"]);

    assert_eq!(
        json(&out)["error"]["kind"],
        "key_store_access_denied",
        "{}",
        stdout(&out)
    );
    let msg = message(&out);
    assert!(
        msg.contains("service nexus-flow") && msg.contains("account manufaktio-staging"),
        "{msg}"
    );
    assert!(msg.contains("Keychain Access"), "{msg}");
    s.host.refuses_key_store.store(false, Ordering::SeqCst);
    let status = nxs(&s.host, &s.base, &s.repo, &["sync", "--status"]);
    assert_eq!(json(&status)["sign_in"], "signed_in");
    fs::remove_dir_all(&s.base).unwrap();
}

#[test]
fn a_backend_that_answers_503_is_tried_again_and_the_sync_times_out_as_usual() {
    let s = signed_in("sync-manufaktio-503");
    s.fake.state.lock().unwrap().token_status = Some(503);

    let out = nxs(&s.host, &s.base, &s.repo, &["sync", "--timeout", "2"]);

    assert_eq!(json(&out)["error"]["kind"], "timeout", "{}", stdout(&out));
    let status = nxs(&s.host, &s.base, &s.repo, &["sync", "--status"]);
    assert_eq!(json(&status)["sign_in"], "signed_in");
    fs::remove_dir_all(&s.base).unwrap();
}

#[test]
fn a_relay_other_than_the_stage_s_gets_no_token() {
    let s = signed_in("sync-manufaktio-other-relay");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let other = format!("ws://{}", listener.local_addr().unwrap());
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let heard = Arc::clone(&seen);
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buf = [0u8; 512];
            let n = std::io::Read::read(&mut stream, &mut buf).unwrap_or(0);
            heard
                .lock()
                .unwrap()
                .push(String::from_utf8_lossy(&buf[..n]).into_owned());
        }
    });
    let set = nxs(
        &s.host,
        &s.base,
        &s.repo,
        &["sync", "--relay", &other, "--status"],
    );
    assert_eq!(set.code, 0, "{}", stdout(&set));

    let _ = nxs(&s.host, &s.base, &s.repo, &["sync", "--timeout", "1"]);

    assert!(!s.fake.methods().contains(&"relayApi.token".to_owned()));
    let seen = seen.lock().unwrap();
    assert!(!seen.is_empty(), "nothing connected to the other relay");
    assert!(seen.iter().all(|r| !r.contains("access_token")), "{seen:?}");
    fs::remove_dir_all(&s.base).unwrap();
}

#[test]
fn a_backend_call_that_answers_401_renews_the_access_token_and_is_tried_once_more() {
    let s = signed_in("sync-manufaktio-401");
    let stage = s.fake.stage("staging");
    let endpoints = nxs::manufaktio::broker::discover(&stage).unwrap();
    let host: Arc<dyn nxs::manufaktio::Host> = s.host.clone();
    let item = SignInItem::of("staging", &options(&s.base.join("data")).data);
    let signed = Signed::signed_in(host, stage, item, endpoints, "expired".to_owned());

    let answer = signed.call("relayApi.accountIdentity", &[]).unwrap();

    assert_eq!(answer["known"], false);
    let calls = s.fake.state.lock().unwrap().calls.clone();
    let last_two: Vec<_> = calls.iter().rev().take(2).collect();
    assert_eq!(last_two[1].1, "expired");
    assert_ne!(last_two[0].1, "expired");
    let renewals = s.fake.state.lock().unwrap().token_requests.clone();
    assert_eq!(renewals.last().unwrap()["grant_type"], "refresh_token");
    fs::remove_dir_all(&s.base).unwrap();
}
