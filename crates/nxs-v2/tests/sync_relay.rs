//! `nxs sync` end to end against NoCentralDB's in-process test relay (RFC 0001, "Sync";
//! "Creating and finding a space"; NXS-228): a ticket written on one device reaches another
//! device of the developer after each runs `nxs sync`, and a relay that does not allow the
//! space's creator refuses the space, which stays local, and `nxs sync` and `nxs sync --status`
//! say so.

mod common;

use std::fs;
use std::path::Path;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_seam::testing::relay::Relay;
use nxs_v2::Outcome;

/// Runs `nxs <args>` in `dir` as the developer's second device, with the data directory
/// `base/second`.
fn second(base: &Path, dir: &Path, args: &[&str]) -> Outcome {
    let data = base.join("second");
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    nxs_v2::run(argv, dir, || Ok(options(&data)))
}

fn ok(out: Outcome) -> serde_json::Value {
    assert_eq!(out.code, 0, "{}", stdout(&out));
    json(&out)
}

#[test]
fn a_ticket_written_on_one_device_reaches_another_after_nxs_sync() {
    let base = scratch("sync-relay-reaches");
    let repo = base.join("repo");
    ok(nxs(&base, &repo, &["init"]));
    let invitation = ok(second(&base, &repo, &["device", "join", "--request"]))["invitation"]
        .as_str()
        .unwrap()
        .to_owned();
    let answer = ok(nxs(&base, &repo, &["device", "pair", &invitation]))["answer"]
        .as_str()
        .unwrap()
        .to_owned();
    ok(second(
        &base,
        &repo,
        &["device", "join", "--answer", &answer],
    ));
    let setup = options(&base.join("data"));
    let relay = block_on(Relay::allowing(&setup.data, setup.keys));
    let url = relay.url();
    ok(nxs(
        &base,
        &repo,
        &["sync", "--relay", &url, "--timeout", "30"],
    ));
    ok(second(
        &base,
        &repo,
        &["sync", "--relay", &url, "--timeout", "30"],
    ));

    let created = ok(nxs(
        &base,
        &repo,
        &[
            "ticket",
            "create",
            "--type",
            "feature",
            "--title",
            "Reaches the second device",
            "--description",
            "Written on the first",
        ],
    ));
    let key = created["key"].as_str().unwrap();
    let first = ok(nxs(&base, &repo, &["sync", "--timeout", "30"]));
    let synced = ok(second(&base, &repo, &["sync", "--timeout", "30"]));
    let shown = ok(second(&base, &repo, &["ticket", "show", key]));

    assert_eq!(first["unconfirmed"], 0, "{first}");
    assert_eq!(synced["unconfirmed"], 0, "{synced}");
    assert_eq!(shown["title"], "Reaches the second device", "{shown}");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_relay_that_refuses_the_creator_is_reported_by_sync_and_status() {
    let base = scratch("sync-relay-refused");
    let repo = base.join("repo");
    let space = ok(nxs(&base, &repo, &["init"]))["space"]
        .as_str()
        .unwrap()
        .to_owned();
    let relay = Relay::refusing();
    ok(nxs(
        &base,
        &repo,
        &["sync", "--relay", &relay.url(), "--status"],
    ));

    let out = nxs(&base, &repo, &["sync", "--timeout", "30"]);
    let status = ok(nxs(&base, &repo, &["sync", "--status"]));

    assert_eq!(out.code, 1, "{}", stdout(&out));
    let error = &json(&out)["error"];
    assert_eq!(error["kind"], "refused", "{error}");
    let msg = error["msg"].as_str().unwrap();
    assert!(msg.contains(&space) && msg.contains("not_allowed"), "{msg}");
    let refused = status["refused"]
        .as_array()
        .expect("a list of refused spaces");
    assert_eq!(refused.len(), 1, "{status}");
    assert_eq!(refused[0]["space"], space.as_str(), "{status}");
    assert_eq!(refused[0]["code"], "not_allowed", "{status}");
    assert!(refused[0]["changes"].as_u64().unwrap() > 0, "{status}");
    assert!(status["synced_at"].is_null(), "{status}");
    let text = stdout(&nxs(&base, &repo, &["sync", "--status", "--md"]));
    let line = format!("- space `{space}`: the relay refused ");
    assert!(
        text.contains(&line) && text.contains("`not_allowed`"),
        "{text}"
    );
    fs::remove_dir_all(&base).unwrap();
}
