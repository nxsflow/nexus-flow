//! `nxs account identity` (NXS-308): `{"account_identity": …}` in JSON, and with `--md` the
//! account's identity alone, 64 lowercase hex digits and a newline, so it can go straight into a
//! relay's allowlist (`RELAY_ALLOWED_ACCOUNTS`). The JSON commands that carry it as
//! `account_identity` are unchanged (`account_identity.rs`).

mod common;

use std::fs;
use std::path::Path;

use common::{json, nxs, options, scratch, stdout};
use nexus_flow_seam::testing::relay::Relay;
use nxs_v2::Outcome;
use serde_json::Value;

/// Runs `nxs <args>` in `dir` as a second device, with the data directory `base/new-data`.
fn new_device(base: &Path, dir: &Path, args: &[&str]) -> Outcome {
    let data = base.join("new-data");
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    nxs_v2::run(argv, dir, || Ok(options(&data)))
}

fn ok(out: Outcome) -> Value {
    assert_eq!(out.code, 0, "{}", stdout(&out));
    json(&out)
}

/// The identity `nxs init` prints in its JSON.
fn init(base: &Path, repo: &Path) -> String {
    let init = ok(nxs(base, repo, &["init"]));
    init["account_identity"].as_str().unwrap().to_owned()
}

#[test]
fn prints_the_identity_init_names_in_json_and_alone_with_md() {
    let base = scratch("account-identity");
    let repo = base.join("repo");
    let identity = init(&base, &repo);

    let out = nxs(&base, &repo, &["account", "identity"]);
    let md = nxs(&base, &repo, &["account", "identity", "--md"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(
        stdout(&out),
        format!("{{\"account_identity\":\"{identity}\"}}\n")
    );
    assert!(out.stderr.is_empty(), "{:?}", out.stderr);
    assert_eq!(md.code, 0, "{}", stdout(&md));
    assert_eq!(stdout(&md), format!("{identity}\n"));
    assert!(md.stderr.is_empty(), "{:?}", md.stderr);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_relay_that_allows_what_it_printed_admits_the_space() {
    let base = scratch("account-identity-relay");
    let repo = base.join("repo");
    init(&base, &repo);
    let printed = stdout(&nxs(&base, &repo, &["account", "identity", "--md"]));
    let relay = Relay::allowing_identity(printed.trim_end_matches('\n'));

    let synced = ok(nxs(
        &base,
        &repo,
        &["sync", "--relay", &relay.url(), "--timeout", "30"],
    ));

    assert_eq!(synced["unconfirmed"], 0, "{synced}");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_paired_device_prints_the_identity_of_the_account_it_joined() {
    let base = scratch("account-identity-paired");
    let repo = base.join("repo");
    let identity = init(&base, &repo);
    let requested = ok(new_device(&base, &repo, &["device", "join", "--request"]));
    let invitation = requested["invitation"].as_str().unwrap().to_owned();
    let paired = ok(nxs(&base, &repo, &["device", "pair", &invitation]));
    let answer = paired["answer"].as_str().unwrap().to_owned();
    ok(new_device(
        &base,
        &repo,
        &["device", "join", "--answer", &answer],
    ));

    let out = ok(new_device(&base, &repo, &["account", "identity"]));

    assert_eq!(out["account_identity"], identity.as_str(), "{out}");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn before_init_it_fails_with_no_workspace() {
    let base = scratch("account-identity-no-init");
    let repo = base.join("repo");

    let out = nxs(&base, &repo, &["account", "identity"]);

    assert_eq!(out.code, 1, "{}", stdout(&out));
    assert_eq!(
        json(&out)["error"]["kind"],
        "no_workspace",
        "{}",
        stdout(&out)
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_device_waiting_to_be_paired_fails_with_not_found() {
    let base = scratch("account-identity-waiting");
    let repo = base.join("repo");
    init(&base, &repo);
    ok(new_device(&base, &repo, &["device", "join", "--request"]));

    let out = new_device(&base, &repo, &["account", "identity"]);

    assert_eq!(out.code, 1, "{}", stdout(&out));
    assert_eq!(json(&out)["error"]["kind"], "not_found", "{}", stdout(&out));
    fs::remove_dir_all(&base).unwrap();
}
