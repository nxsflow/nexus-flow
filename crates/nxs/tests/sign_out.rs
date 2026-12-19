//! `nxs sign-out` (RFC 0001, "Sync", **Signing in to manufakt.io.**; NXS-408): it revokes the
//! refresh token at the broker where it can reach it, removes it from the key store, and leaves
//! the device's database and account as they are. It prints `{stage}`, the stage it signed out
//! of, and the device's settings no longer name a sign-in, so `nxs sync --status` reports
//! `sign_in: null`.
//!
//! A key store that cannot give `nxs` the refresh token does not stop it (NXS-576): it skips the
//! revoke, says in one warning line which key store item to remove, and still removes the sign-in
//! from the device's settings, so the next `nxs sync` offers the setup again.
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
use nexus_flow_facade::Engine;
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

fn signed_in(base: &Path, fake: &Manufaktio) -> Arc<FakeHost> {
    let host = FakeHost::on(fake);
    let out = nxs(
        &host,
        base,
        &base.join("repo"),
        &["sign-in", "--stage", "staging"],
    );
    assert_eq!(out.code, 0, "{} {}", stdout(&out), stderr(&out));
    host
}

#[test]
fn sign_out_revokes_the_refresh_token_removes_it_and_keeps_the_account() {
    let base = scratch("sign-out");
    let fake = Manufaktio::start(Known::Unknown);
    let host = signed_in(&base, &fake);
    let refresh = host.refresh_token_of("staging").expect("a refresh token");
    let account = block_on(Engine::device_account_with(options(&base.join("data")))).unwrap();

    let out = nxs(&host, &base, &base.join("repo"), &["sign-out"]);

    assert_eq!(out.code, 0, "{} {}", stdout(&out), stderr(&out));
    let printed = json(&out);
    assert_eq!(
        printed,
        serde_json::json!({"stage": "staging"}),
        "{printed}"
    );
    assert_eq!(fake.state.lock().unwrap().revoked, vec![refresh]);
    assert_eq!(host.refresh_token_of("staging"), None);
    let settings = device_toml(&base);
    assert!(!settings.contains("manufaktio"), "{settings}");
    let after = block_on(Engine::device_account_with(options(&base.join("data")))).unwrap();
    assert!(after.is_some());
    assert_eq!(after, account, "the device's account changed");
    let md = nxs(&host, &base, &base.join("repo"), &["sign-out", "--md"]);
    assert!(stdout(&md).contains("nxs sign-in"), "{}", stdout(&md));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn sign_out_removes_the_refresh_token_when_the_broker_cannot_be_reached() {
    let base = scratch("sign-out-offline");
    let fake = Manufaktio::start(Known::Unknown);
    let host = signed_in(&base, &fake);
    fake.state.lock().unwrap().broker_down = true;

    let out = nxs(&host, &base, &base.join("repo"), &["sign-out"]);

    assert_eq!(out.code, 0, "{} {}", stdout(&out), stderr(&out));
    assert_eq!(json(&out)["stage"], "staging");
    assert!(fake.state.lock().unwrap().revoked.is_empty());
    assert_eq!(host.refresh_token_of("staging"), None);
    assert!(!device_toml(&base).contains("manufaktio"));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn sign_out_on_a_device_that_is_not_signed_in_changes_nothing() {
    let base = scratch("sign-out-none");
    let fake = Manufaktio::start(Known::Unknown);
    let host = FakeHost::on(&fake);

    let out = nxs(&host, &base, &base.join("repo"), &["sign-out"]);

    assert_eq!(out.code, 0, "{} {}", stdout(&out), stderr(&out));
    assert_eq!(json(&out), serde_json::json!({"stage": null}));
    assert!(fake.state.lock().unwrap().revoked.is_empty());
    assert!(!options(&base.join("data")).data.device().exists());
    fs::remove_dir_all(&base).unwrap();
}

/// NXS-576: a key store that cannot be reached does not leave the device signed in.
#[test]
fn sign_out_clears_the_sign_in_when_the_key_store_cannot_be_reached() {
    let base = scratch("sign-out-no-key-store");
    let fake = Manufaktio::start(Known::Unknown);
    let host = signed_in(&base, &fake);
    host.no_key_store.store(true, Ordering::SeqCst);

    let out = nxs(&host, &base, &base.join("repo"), &["sign-out"]);

    assert_eq!(out.code, 0, "{} {}", stdout(&out), stderr(&out));
    assert_eq!(json(&out), serde_json::json!({"stage": "staging"}));
    assert!(
        fake.state.lock().unwrap().revoked.is_empty(),
        "nothing to revoke"
    );
    assert!(!device_toml(&base).contains("manufaktio"));
    let warning = stderr(&out);
    assert_eq!(warning.lines().count(), 1, "one line: {warning}");
    assert!(warning.starts_with("warning: "), "{warning}");
    assert!(warning.contains("could not be revoked"), "{warning}");
    assert!(
        warning.contains("service nexus-flow") && warning.contains("account manufaktio-staging"),
        "names the item to remove: {warning}"
    );
    host.no_key_store.store(false, Ordering::SeqCst);
    let status = nxs(&host, &base, &base.join("repo"), &["sync", "--status"]);
    assert_eq!(
        json(&status)["sign_in"],
        serde_json::Value::Null,
        "{}",
        stdout(&status)
    );
    fs::remove_dir_all(&base).unwrap();
}

/// NXS-576: a key store that refuses the refresh token to this build does not leave the device
/// signed in either.
#[test]
fn sign_out_clears_the_sign_in_when_the_key_store_refuses_the_refresh_token() {
    let base = scratch("sign-out-refused");
    let fake = Manufaktio::start(Known::Unknown);
    let host = signed_in(&base, &fake);
    host.refuses_key_store.store(true, Ordering::SeqCst);

    let out = nxs(&host, &base, &base.join("repo"), &["sign-out"]);

    assert_eq!(out.code, 0, "{} {}", stdout(&out), stderr(&out));
    assert_eq!(json(&out), serde_json::json!({"stage": "staging"}));
    assert!(fake.state.lock().unwrap().revoked.is_empty());
    assert!(!device_toml(&base).contains("manufaktio"));
    let warning = stderr(&out);
    assert_eq!(warning.lines().count(), 1, "one line: {warning}");
    assert!(
        warning.contains("could not be revoked")
            && warning.contains("service nexus-flow")
            && warning.contains("account manufaktio-staging"),
        "{warning}"
    );
    fs::remove_dir_all(&base).unwrap();
}
