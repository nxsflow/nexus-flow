//! Joining a further device to the developer's account, end to end (RFC 0001, "Joining a
//! further device", "Public surfaces this RFC brings"): the new device runs `nxs device join
//! --request` on a machine of its own and prints its invitation; the developer's first device runs
//! `nxs device pair <invitation>` and prints the answer; the new device runs `nxs device join
//! --answer <code>` and belongs to the account. Each prints `member_id`, `account_fingerprint`,
//! `account_identity` (NXS-294) and `state`, with the text the next step takes (decided by the
//! owner, NXS-275). A device that
//! already belongs to an account is refused with `conflict`.

mod common;

use std::fs;
use std::path::Path;

use common::{json, nxs, options, scratch, stdout};
use nxs::Outcome;

/// Runs `nxs <args>` in `dir` as the new device, with the data directory `base/new-data`.
fn new_device(base: &Path, dir: &Path, args: &[&str]) -> Outcome {
    let data = base.join("new-data");
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    nxs::run(argv, dir, || Ok(options(&data)))
}

fn keys(value: &serde_json::Value) -> Vec<&str> {
    value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}

#[test]
fn a_second_device_joins_the_account_and_is_a_member_of_the_space() {
    let base = scratch("device-join");
    let repo = base.join("repo");
    assert_eq!(nxs(&base, &repo, &["init"]).code, 0);

    let requested = new_device(&base, &repo, &["device", "join", "--request"]);
    assert_eq!(requested.code, 0, "{}", stdout(&requested));
    let requested = json(&requested);
    assert_eq!(
        keys(&requested),
        [
            "account_fingerprint",
            "account_identity",
            "invitation",
            "member_id",
            "state"
        ],
        "{requested}"
    );
    assert_eq!(requested["state"], "waiting");
    assert_eq!(
        requested["member_id"].as_str().map(str::len),
        Some(64),
        "the waiting device's member id (R16): {requested}"
    );
    assert_eq!(requested["account_fingerprint"], serde_json::Value::Null);
    let invitation = requested["invitation"].as_str().unwrap();

    let paired = nxs(&base, &repo, &["device", "pair", invitation]);
    assert_eq!(paired.code, 0, "{}", stdout(&paired));
    let paired = json(&paired);
    assert_eq!(
        keys(&paired),
        [
            "account_fingerprint",
            "account_identity",
            "answer",
            "member_id",
            "state"
        ],
        "{paired}"
    );
    assert_eq!(paired["state"], "paired");
    let answer = paired["answer"].as_str().unwrap();
    assert!(answer.starts_with("ncdb-pair-1:"), "{answer}");

    let completed = new_device(&base, &repo, &["device", "join", "--answer", answer]);
    assert_eq!(completed.code, 0, "{}", stdout(&completed));
    let completed = json(&completed);
    assert_eq!(
        keys(&completed),
        [
            "account_fingerprint",
            "account_identity",
            "invitation",
            "member_id",
            "state"
        ],
        "{completed}"
    );
    assert_eq!(completed["state"], "paired");
    assert_eq!(completed["member_id"], requested["member_id"]);
    assert_eq!(paired["member_id"], requested["member_id"]);
    assert_eq!(
        completed["account_fingerprint"],
        paired["account_fingerprint"]
    );

    let listed = json(&nxs(&base, &repo, &["member", "list"]));
    let rows = listed.as_array().unwrap();
    let joined = rows
        .iter()
        .find(|row| row["member"] == paired["member_id"])
        .unwrap_or_else(|| panic!("the new device is listed: {listed}"));
    assert_eq!(joined["kind"], "device");
    assert_eq!(joined["role"], "owner");
    assert_eq!(joined["account"], paired["account_fingerprint"]);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_device_that_belongs_to_an_account_is_refused_with_conflict() {
    let base = scratch("device-join-refused");
    let repo = base.join("repo");
    assert_eq!(nxs(&base, &repo, &["init"]).code, 0);

    let refused = nxs(&base, &repo, &["device", "join", "--request"]);

    assert_eq!(refused.code, 1, "{}", stdout(&refused));
    assert_eq!(json(&refused)["error"]["kind"], "conflict");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn join_takes_either_request_or_answer() {
    let base = scratch("device-join-flags");
    let repo = base.join("repo");

    for args in [
        &["device", "join"][..],
        &["device", "join", "--request", "--answer", "x"],
    ] {
        let refused = new_device(&base, &repo, args);
        assert_eq!(refused.code, 1, "{args:?}: {}", stdout(&refused));
        assert_eq!(json(&refused)["error"]["kind"], "validation", "{args:?}");
    }
    assert!(!base.join("new-data").exists(), "nothing was created");
    fs::remove_dir_all(&base).unwrap();
}
