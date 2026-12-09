//! Pairing beside an account the device already holds (RFC 0001, "Sync", **Using manufakt.io's
//! relay.**, "The local data on disk"; NXS-402 (b), NXS-408): `nxs device join` refuses with
//! `conflict` while the device holds an account of its own, saying what would stay behind; only
//! `nxs device join --request --leave-account` pairs the device beside it, into `device-<n>/`
//! beside the untouched `device/`, and from then on `nxs` opens the newest one.

mod common;

use std::fs;
use std::path::Path;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_facade::{DeviceSettings, Engine};
use nxs::Outcome;

/// Runs `nxs <args>` in `dir` as the new device, with the data directory `base/new-data`.
fn new_device(base: &Path, dir: &Path, args: &[&str]) -> Outcome {
    let data = base.join("new-data");
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    nxs::run(argv, dir, || Ok(options(&data)))
}

/// A repository whose space the first device created, and a new device that holds an account of
/// its own; gives the new device's account identity.
fn two_accounts(base: &Path) -> String {
    let repo = base.join("repo");
    assert_eq!(nxs(base, &repo, &["init"]).code, 0);
    block_on(Engine::device_account_create_with(options(
        &base.join("new-data"),
    )))
    .unwrap()
    .unwrap()
}

#[test]
fn join_refuses_with_conflict_and_says_what_would_stay_behind() {
    let base = scratch("device-leave-refused");
    let own = two_accounts(&base);
    let repo = base.join("repo");

    let refused = new_device(&base, &repo, &["device", "join", "--request"]);

    assert_eq!(refused.code, 1, "{}", stdout(&refused));
    let error = &json(&refused)["error"];
    assert_eq!(error["kind"], "conflict");
    let msg = error["msg"].as_str().unwrap();
    assert!(msg.contains(&own), "names the account: {msg}");
    assert!(msg.contains("stay"), "says what stays behind: {msg}");
    assert!(msg.contains("--leave-account"), "names the way out: {msg}");
    assert!(!base.join("new-data").join("device-2").exists());
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn leave_account_pairs_beside_the_old_database_and_nxs_opens_the_newest() {
    let base = scratch("device-leave");
    let own = two_accounts(&base);
    let repo = base.join("repo");
    let person = json(&nxs(&base, &repo, &["account", "identity"]))["account_identity"]
        .as_str()
        .unwrap()
        .to_owned();

    let requested = new_device(
        &base,
        &repo,
        &["device", "join", "--request", "--leave-account"],
    );
    assert_eq!(requested.code, 0, "{}", stdout(&requested));
    let requested = json(&requested);
    assert_eq!(requested["state"], "waiting");
    let paired = nxs(
        &base,
        &repo,
        &["device", "pair", requested["invitation"].as_str().unwrap()],
    );
    assert_eq!(paired.code, 0, "{}", stdout(&paired));
    let answer = json(&paired)["answer"].as_str().unwrap().to_owned();
    let completed = new_device(&base, &repo, &["device", "join", "--answer", &answer]);
    assert_eq!(completed.code, 0, "{}", stdout(&completed));
    assert_eq!(json(&completed)["account_identity"], person.as_str());

    let data = base.join("new-data");
    assert!(data.join("device").is_dir(), "the old database is gone");
    assert!(data.join("device-2").is_dir(), "no database beside it");
    let identity = new_device(&base, &repo, &["account", "identity"]);
    assert_eq!(identity.code, 0, "{}", stdout(&identity));
    assert_eq!(json(&identity)["account_identity"], person.as_str());
    assert_ne!(json(&identity)["account_identity"], own.as_str());
    let listed = new_device(&base, &repo, &["member", "list"]);
    assert_eq!(listed.code, 0, "{}", stdout(&listed));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn leave_account_forgets_the_old_database_s_last_sync() {
    let base = scratch("device-leave-synced");
    two_accounts(&base);
    let repo = base.join("repo");
    let data = options(&base.join("new-data")).data;
    let mut settings = DeviceSettings::read(&data).unwrap();
    settings.synced_at = Some(1_700_000_000);
    settings.write(&data).unwrap();

    let requested = new_device(
        &base,
        &repo,
        &["device", "join", "--request", "--leave-account"],
    );
    assert_eq!(requested.code, 0, "{}", stdout(&requested));
    let invitation = json(&requested)["invitation"].as_str().unwrap().to_owned();
    let paired = nxs(&base, &repo, &["device", "pair", &invitation]);
    let answer = json(&paired)["answer"].as_str().unwrap().to_owned();
    let completed = new_device(&base, &repo, &["device", "join", "--answer", &answer]);
    assert_eq!(completed.code, 0, "{}", stdout(&completed));

    let status = new_device(&base, &repo, &["sync", "--status"]);
    assert_eq!(status.code, 0, "{}", stdout(&status));
    assert!(json(&status)["synced_at"].is_null(), "{}", stdout(&status));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn leave_account_goes_only_with_request() {
    let base = scratch("device-leave-flags");
    let repo = base.join("repo");

    let out = new_device(
        &base,
        &repo,
        &["device", "join", "--answer", "x", "--leave-account"],
    );

    assert_eq!(out.code, 1, "{}", stdout(&out));
    assert_eq!(json(&out)["error"]["kind"], "validation");
    fs::remove_dir_all(&base).unwrap();
}
