//! The account's identity, as a relay's allowlist names it (NoCentralDB RFC 0015; NXS-294): 64
//! lowercase hex digits, printed as `account_identity` by `nxs init`, by `nxs device pair` and
//! `nxs device join --answer`, and on `nxs member list`'s rows of this device's own account. The
//! first device of an account reads it from `nxs init`, and a relay that allows only that identity
//! admits the space.

mod common;

use std::fs;
use std::path::Path;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_seam::testing::{self, relay::Relay};
use nxs_v2::Outcome;
use serde_json::Value;

/// Runs `nxs <args>` in `dir` as a new device, with the data directory `base/new-data`.
fn new_device(base: &Path, dir: &Path, args: &[&str]) -> Outcome {
    let data = base.join("new-data");
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    nxs_v2::run(argv, dir, || Ok(options(&data)))
}

fn ok(out: Outcome) -> Value {
    assert_eq!(out.code, 0, "{}", stdout(&out));
    json(&out)
}

/// The identity `nxs init` printed, checked to be 64 lowercase hex digits.
fn identity(init: &Value) -> String {
    let identity = init["account_identity"]
        .as_str()
        .unwrap_or_else(|| panic!("init prints account_identity: {init}"))
        .to_owned();
    assert_eq!(identity.len(), 64, "{identity}");
    assert!(
        identity
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
        "{identity}"
    );
    identity
}

#[test]
fn the_identity_init_prints_is_admitted_by_a_relay_that_allows_only_it() {
    let base = scratch("identity-relay");
    let repo = base.join("repo");
    let identity = identity(&ok(nxs(&base, &repo, &["init"])));
    let relay = Relay::allowing_identity(&identity);

    let synced = ok(nxs(
        &base,
        &repo,
        &["sync", "--relay", &relay.url(), "--timeout", "30"],
    ));
    let status = ok(nxs(&base, &repo, &["sync", "--status"]));

    assert_eq!(synced["unconfirmed"], 0, "{synced}");
    assert_eq!(status["refused"], Value::Array(Vec::new()), "{status}");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_relay_that_allows_another_identity_refuses_the_space() {
    let base = scratch("identity-relay-other");
    let repo = base.join("repo");
    let identity = identity(&ok(nxs(&base, &repo, &["init"])));
    let other = if identity.starts_with('0') {
        "1".repeat(64)
    } else {
        "0".repeat(64)
    };
    let relay = Relay::allowing_identity(&other);

    let out = nxs(
        &base,
        &repo,
        &["sync", "--relay", &relay.url(), "--timeout", "30"],
    );

    assert_eq!(out.code, 1, "{}", stdout(&out));
    assert_eq!(json(&out)["error"]["kind"], "refused", "{}", stdout(&out));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn init_prints_the_same_identity_every_time_and_in_markdown() {
    let base = scratch("identity-init");
    let repo = base.join("repo");
    let first = identity(&ok(nxs(&base, &repo, &["init"])));

    let again = identity(&ok(nxs(&base, &repo, &["init"])));
    let text = stdout(&nxs(&base, &repo, &["init", "--md"]));

    assert_eq!(again, first);
    assert!(
        text.contains(&format!("- the account's identity is `{first}`")),
        "{text}"
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn pair_and_join_print_the_identity_of_the_account_the_device_joined() {
    let base = scratch("identity-device");
    let repo = base.join("repo");
    let identity = identity(&ok(nxs(&base, &repo, &["init"])));

    let requested = ok(new_device(&base, &repo, &["device", "join", "--request"]));
    let invitation = requested["invitation"].as_str().unwrap().to_owned();
    let paired = ok(nxs(&base, &repo, &["device", "pair", &invitation]));
    let answer = paired["answer"].as_str().unwrap().to_owned();
    let completed = ok(new_device(
        &base,
        &repo,
        &["device", "join", "--answer", &answer],
    ));

    assert_eq!(requested["account_identity"], Value::Null, "{requested}");
    assert_eq!(paired["account_identity"], identity.as_str(), "{paired}");
    assert_eq!(
        completed["account_identity"],
        identity.as_str(),
        "{completed}"
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn member_list_names_the_identity_on_this_accounts_rows_only() {
    let base = scratch("identity-members");
    let repo = base.join("repo");
    let identity = identity(&ok(nxs(&base, &repo, &["init"])));
    let invitation = block_on(testing::other_device(&base.join("other")));
    let fingerprint = testing::fingerprint(&invitation);
    ok(nxs(
        &base,
        &repo,
        &[
            "member",
            "add",
            &invitation,
            "--role",
            "developer",
            "--fingerprint",
            &fingerprint,
        ],
    ));

    let listed = ok(nxs(&base, &repo, &["member", "list"]));
    let text = stdout(&nxs(&base, &repo, &["member", "list", "--md"]));

    let rows = listed.as_array().unwrap();
    let own = rows.iter().find(|r| r["role"] == "owner").unwrap();
    let other = rows.iter().find(|r| r["role"] == "developer").unwrap();
    assert_eq!(own["account_identity"], identity.as_str(), "{listed}");
    assert_eq!(other["account_identity"], Value::Null, "{listed}");
    assert!(other.get("account_identity").is_some(), "{listed}");
    assert!(text.contains("| account_identity |"), "{text}");
    assert_eq!(text.matches(&identity).count(), 1, "{text}");
    fs::remove_dir_all(&base).unwrap();
}
