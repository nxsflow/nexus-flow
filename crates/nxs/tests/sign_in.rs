//! `nxs sign-in [--stage prod|staging]` (RFC 0001, "Sync", **Signing in to manufakt.io.**;
//! NXS-403; RFC 0012, NXS-536): it signs the device in through manufakt.io's connect page, which
//! sends the system browser through the authorization code flow and PKCE (S256), a loopback redirect to `http://127.0.0.1:<port>/callback`, the scopes
//! `openid email groups offline_access app:api`, the backend's API as `resource` and
//! `prompt=consent`. The refresh token goes into the key store and the access token stays in
//! memory. It then asks the backend for the account's identity and prints
//! `{stage, account_identity, account, left_behind}`:
//!
//! - unknown, and the device holds no account: `created`;
//! - unknown, and the device holds one: `kept`;
//! - known, and the device's own: `same`;
//! - known, and another: `pair`, with `left_behind` when the device holds an account of its own.
//!
//! An answer it cannot read creates nothing and records nothing. A key store that holds the
//! refresh token's item but refuses it to this build is `key_store_access_denied`, which names the
//! item and gives the advice the device keys get (NXS-576).
//!
//! The broker, the backend and the key store are fakes (`common/manufaktio.rs`).

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;

use std::fs;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use common::{block_on, json, options, scratch, stderr, stdout};
use manufaktio::{FakeHost, Known, Manufaktio};
use nexus_flow_facade::{Engine, KEYCHAIN_ADVICE};
use nxs::Outcome;

/// Runs `nxs <args>` in `dir` with `host`, with the data directory `base/data`.
fn nxs(host: &Arc<FakeHost>, base: &Path, dir: &Path, args: &[&str]) -> Outcome {
    let data = base.join("data");
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    let host: Arc<dyn nxs::manufaktio::Host> = host.clone();
    nxs::run_hosted(host, argv, dir, || Ok(options(&data)))
}

/// The device's settings file, or nothing when there is none.
fn device_toml(base: &Path) -> String {
    fs::read_to_string(options(&base.join("data")).data.settings()).unwrap_or_default()
}

/// Every file under `dir`, as text where it is text.
fn files_text(dir: &Path) -> String {
    let mut text = String::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                text.push_str(&files_text(&path));
            } else if let Ok(bytes) = fs::read(&path) {
                text.push_str(&String::from_utf8_lossy(&bytes));
            }
        }
    }
    text
}

#[test]
fn sign_in_uses_pkce_through_the_browser_keeps_the_refresh_token_and_creates_the_account() {
    let base = scratch("sign-in-created");
    let fake = Manufaktio::start(Known::Unknown);
    let host = FakeHost::on(&fake);

    let out = nxs(
        &host,
        &base,
        &base.join("repo"),
        &["sign-in", "--stage", "staging"],
    );

    assert_eq!(out.code, 0, "{} {}", stdout(&out), stderr(&out));
    let printed = json(&out);
    assert_eq!(printed["stage"], "staging");
    assert_eq!(printed["account"], "created");
    assert!(printed["account_identity"].is_null(), "{printed}");
    assert_eq!(printed["left_behind"], false);
    let text = stdout(&out);
    let at = |key: &str| text.find(&format!("\"{key}\":")).expect(key);
    assert!(
        at("stage") < at("account_identity")
            && at("account_identity") < at("account")
            && at("account") < at("left_behind"),
        "{text}"
    );

    let state = fake.state.lock().unwrap();
    let authorize = &state.authorize[0];
    assert_eq!(authorize["response_type"], "code");
    assert_eq!(authorize["client_id"], "manufaktio-desktop");
    assert_eq!(authorize["code_challenge_method"], "S256");
    assert_eq!(
        authorize["scope"],
        "openid email groups offline_access app:api"
    );
    assert_eq!(authorize["resource"], "https://app.staging.example/api");
    assert_eq!(authorize["prompt"], "consent");
    let redirect = &authorize["redirect_uri"];
    assert!(
        redirect.starts_with("http://127.0.0.1:") && redirect.ends_with("/callback"),
        "{redirect}"
    );
    let exchange = &state.token_requests[0];
    assert_eq!(exchange["grant_type"], "authorization_code");
    assert_eq!(exchange["resource"], "https://app.staging.example/api");
    assert_eq!(&exchange["redirect_uri"], redirect);
    assert_eq!(state.calls[0].0, "relayApi.accountIdentity");
    let access = state.calls[0].1.clone();
    drop(state);

    let refresh = host.refresh_token_of("staging").expect("a refresh token");
    let on_disk = files_text(&base);
    assert!(
        !on_disk.contains(&refresh),
        "the refresh token was written to disk"
    );
    assert!(
        !on_disk.contains(&access),
        "the access token was written to disk"
    );
    let identity = block_on(Engine::device_account_with(options(&base.join("data")))).unwrap();
    assert!(identity.is_some(), "no account was created");
    let settings = device_toml(&base);
    assert!(settings.contains("stage = \"staging\""), "{settings}");
    assert!(
        !settings.contains("relay ="),
        "a fixed relay connects without a token: {settings}"
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn sign_in_keeps_the_account_the_device_holds_when_the_backend_knows_none() {
    let base = scratch("sign-in-kept");
    let fake = Manufaktio::start(Known::Unknown);
    let host = FakeHost::on(&fake);
    let own = block_on(Engine::device_account_create_with(options(
        &base.join("data"),
    )))
    .unwrap()
    .unwrap();

    let out = nxs(&host, &base, &base.join("repo"), &["sign-in"]);

    assert_eq!(out.code, 0, "{}", stderr(&out));
    assert_eq!(json(&out)["account"], "kept");
    assert_eq!(json(&out)["left_behind"], false);
    let after = block_on(Engine::device_account_with(options(&base.join("data")))).unwrap();
    assert_eq!(after, Some(own));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn sign_in_reports_same_when_the_backend_knows_the_device_s_own_account() {
    let base = scratch("sign-in-same");
    let own = block_on(Engine::device_account_create_with(options(
        &base.join("data"),
    )))
    .unwrap()
    .unwrap();
    let fake = Manufaktio::start(Known::Identity(own.clone()));
    let host = FakeHost::on(&fake);

    let out = nxs(&host, &base, &base.join("repo"), &["sign-in"]);

    assert_eq!(out.code, 0, "{}", stderr(&out));
    assert_eq!(json(&out)["account"], "same");
    assert_eq!(json(&out)["account_identity"], own.as_str());
    assert_eq!(json(&out)["left_behind"], false);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn sign_in_reports_pair_and_left_behind_when_the_backend_knows_another_account() {
    let base = scratch("sign-in-pair");
    let other = "ab".repeat(32);
    block_on(Engine::device_account_create_with(options(
        &base.join("data"),
    )))
    .unwrap();
    let fake = Manufaktio::start(Known::Identity(other.clone()));
    let host = FakeHost::on(&fake);

    let out = nxs(&host, &base, &base.join("repo"), &["sign-in"]);

    assert_eq!(out.code, 0, "{}", stderr(&out));
    assert_eq!(json(&out)["account"], "pair");
    assert_eq!(json(&out)["account_identity"], other.as_str());
    assert_eq!(json(&out)["left_behind"], true);
    let md = nxs(&host, &base, &base.join("repo"), &["sign-in", "--md"]);
    assert!(stdout(&md).contains("nxs device join"), "{}", stdout(&md));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn sign_in_on_a_device_without_an_account_pairs_and_creates_none_when_another_is_known() {
    let base = scratch("sign-in-pair-fresh");
    let fake = Manufaktio::start(Known::Identity("cd".repeat(32)));
    let host = FakeHost::on(&fake);

    let out = nxs(&host, &base, &base.join("repo"), &["sign-in"]);

    assert_eq!(out.code, 0, "{}", stderr(&out));
    assert_eq!(json(&out)["account"], "pair");
    assert_eq!(json(&out)["left_behind"], false);
    assert!(!options(&base.join("data")).data.device().exists());
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn sign_in_creates_no_account_and_records_nothing_when_the_answer_cannot_be_read() {
    let base = scratch("sign-in-broken");
    let fake = Manufaktio::start(Known::Broken);
    let host = FakeHost::on(&fake);

    let out = nxs(&host, &base, &base.join("repo"), &["sign-in"]);

    assert_ne!(out.code, 0);
    assert!(stdout(&out).contains("nxs sign-in"), "{}", stdout(&out));
    assert!(!options(&base.join("data")).data.device().exists());
    assert!(!device_toml(&base).contains("manufaktio"));
    assert_eq!(host.refresh_token_of("prod"), None);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_sign_in_the_person_denies_stores_nothing() {
    let base = scratch("sign-in-denied");
    let fake = Manufaktio::start(Known::Unknown);
    fake.state.lock().unwrap().deny = true;
    let host = FakeHost::on(&fake);

    let out = nxs(&host, &base, &base.join("repo"), &["sign-in"]);

    assert_ne!(out.code, 0);
    assert!(stdout(&out).contains("access_denied"), "{}", stdout(&out));
    assert_eq!(host.refresh_token_of("prod"), None);
    assert!(fake.state.lock().unwrap().token_requests.is_empty());
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_stage_nxs_does_not_know_is_refused() {
    let base = scratch("sign-in-stage");
    let fake = Manufaktio::start(Known::Unknown);
    let host = FakeHost::on(&fake);

    let out = nxs(
        &host,
        &base,
        &base.join("repo"),
        &["sign-in", "--stage", "dev"],
    );

    assert_ne!(out.code, 0);
    assert_eq!(
        json(&out)["error"]["kind"],
        "validation",
        "{}",
        stdout(&out)
    );
    assert!(host.opened.lock().unwrap().is_empty());
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn the_stages_are_those_of_rfc_0001() {
    let prod = nxs::manufaktio::Stage::named("prod").unwrap();
    assert_eq!(prod.issuer, "https://id.nxsflow.com");
    assert_eq!(prod.client_id, "manufaktio-desktop");
    assert_eq!(prod.resource, "https://app.manufakt.io/api");
    assert_eq!(prod.backend, "https://app.manufakt.io/aws-blocks/api");
    assert_eq!(prod.connect, "https://app.manufakt.io/connect");
    assert_eq!(prod.relay, "wss://sync.manufakt.io/");
    let staging = nxs::manufaktio::Stage::named("staging").unwrap();
    assert_eq!(staging.issuer, "https://id.staging.nxsflow.com");
    assert_eq!(staging.client_id, "manufaktio-desktop");
    assert_eq!(staging.resource, "https://app.staging.manufakt.io/api");
    assert_eq!(
        staging.backend,
        "https://app.staging.manufakt.io/aws-blocks/api"
    );
    assert_eq!(staging.connect, "https://app.staging.manufakt.io/connect");
    assert_eq!(staging.relay, "wss://sync.staging.manufakt.io/");
    assert_eq!(nxs::manufaktio::Stage::named("dev"), None);
}

/// NXS-576: a key store that refuses the refresh token's item to this build is no missing key
/// store: the sign-in names the item and says what to do, and records nothing.
#[test]
fn a_key_store_that_refuses_the_refresh_token_is_key_store_access_denied() {
    let base = scratch("sign-in-refused");
    let fake = Manufaktio::start(Known::Unknown);
    let host = FakeHost::on(&fake);
    host.refuses_key_store.store(true, Ordering::SeqCst);

    let out = nxs(
        &host,
        &base,
        &base.join("repo"),
        &["sign-in", "--stage", "staging"],
    );

    assert_eq!(out.code, 1, "{}", stdout(&out));
    let error = &json(&out)["error"];
    assert_eq!(error["kind"], "key_store_access_denied", "{error}");
    let msg = error["msg"].as_str().unwrap();
    assert!(
        msg.contains("service nexus-flow") && msg.contains("account manufaktio-staging"),
        "names the item: {msg}"
    );
    assert!(
        msg.ends_with(KEYCHAIN_ADVICE),
        "the device keys' advice: {msg}"
    );
    assert!(!device_toml(&base).contains("manufaktio"));
    fs::remove_dir_all(&base).unwrap();
}

/// NXS-576: a key store that cannot be reached stays `no_key_store`.
#[test]
fn a_key_store_that_cannot_be_reached_stays_no_key_store() {
    let base = scratch("sign-in-no-key-store");
    let fake = Manufaktio::start(Known::Unknown);
    let host = FakeHost::on(&fake);
    host.no_key_store.store(true, Ordering::SeqCst);

    let out = nxs(
        &host,
        &base,
        &base.join("repo"),
        &["sign-in", "--stage", "staging"],
    );

    assert_eq!(
        json(&out)["error"]["kind"],
        "no_key_store",
        "{}",
        stdout(&out)
    );
    assert!(!device_toml(&base).contains("manufaktio"));
    fs::remove_dir_all(&base).unwrap();
}
