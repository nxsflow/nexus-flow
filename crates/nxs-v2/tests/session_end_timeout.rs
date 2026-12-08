//! `nxs session end --timeout <seconds>` whose wait times out (RFC 0001, "Ending a session's
//! member"; NXS-310; decision 2026-11-29-NEX-100): the relay pm's session syncs through is gone,
//! so the leaving stays unconfirmed, and `end` refuses with `conflict` and keeps the session's
//! database and keys.
//!
//! The commands that run as the session read `NXS_SESSION` and `NXS_DATA_DIR` from the process's
//! environment, which only the one test of this file sets.

mod common;

use std::fs;
use std::path::Path;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_seam::testing::relay::Relay;
use nxs_v2::Outcome;

/// Runs `nxs <args>` in `dir` as the session `session`, on the session's machine, with the data
/// directory `base/pm-data`.
fn as_session(base: &Path, dir: &Path, session: &str, args: &[&str]) -> Outcome {
    let data = base.join("pm-data");
    std::env::set_var("NXS_DATA_DIR", &data);
    std::env::set_var("NXS_SESSION", session);
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    let out = nxs_v2::run(argv, dir, || Ok(options(&data)));
    std::env::remove_var("NXS_SESSION");
    std::env::remove_var("NXS_DATA_DIR");
    out
}

fn ok(out: Outcome) -> serde_json::Value {
    assert_eq!(out.code, 0, "{}", stdout(&out));
    json(&out)
}

/// A device with `relay`, and pm's session paired into its account, added by it and synced
/// through the relay as its own. Returns the session's id and its member's.
fn paired_pm(base: &Path, repo: &Path, relay: &Relay) -> (String, String) {
    fs::create_dir_all(repo.join("factory/roles")).unwrap();
    fs::write(repo.join("factory/roles/pm.md"), "# Role: pm\n").unwrap();
    let url = relay.url();
    ok(nxs(
        base,
        repo,
        &["sync", "--relay", &url, "--timeout", "30"],
    ));
    let data = base.join("pm-data");
    let argv = ["nxs", "session", "start", "--role", "pm", "--pairing"];
    let started = ok(nxs_v2::run(argv, repo, || Ok(options(&data))));
    let session = started["session"].as_str().unwrap().to_owned();
    let request = started["pairing_request"].as_str().unwrap();
    let response = ok(nxs(base, repo, &["member", "pair", request]))["response"]
        .as_str()
        .unwrap()
        .to_owned();
    let completed = ok(as_session(
        base,
        repo,
        &session,
        &["session", "complete-pairing", &response],
    ));
    let invitation = completed["invitation"].as_str().unwrap();
    ok(nxs(
        base,
        repo,
        &["member", "add", invitation, "--role", "pm"],
    ));
    ok(nxs(base, repo, &["sync", "--timeout", "30"]));
    let synced = ok(as_session(
        base,
        repo,
        &session,
        &["sync", "--relay", &url, "--timeout", "30"],
    ));
    let member = synced["member"].as_str().unwrap().to_owned();
    (session, member)
}

#[test]
fn session_end_whose_wait_times_out_refuses_and_keeps_the_database_and_keys() {
    let base = scratch("session-end-timeout");
    let repo = base.join("repo");
    ok(nxs(&base, &repo, &["init"]));
    let setup = options(&base.join("data"));
    let relay = block_on(Relay::allowing(&setup.data, setup.keys));
    let (session, _) = paired_pm(&base, &repo, &relay);
    drop(relay);

    let refused = as_session(
        &base,
        &repo,
        &session,
        &["session", "end", "--timeout", "1"],
    );

    assert_eq!(refused.code, 1, "{}", stdout(&refused));
    let error = &json(&refused)["error"];
    assert_eq!(error["kind"], "conflict", "{error}");
    assert!(error["msg"].as_str().unwrap().contains("kept"), "{error}");
    let folder = base.join("pm-data/sessions").join(&session);
    assert!(folder.join("db").exists(), "the database was deleted");
    assert!(folder.join("member.keys").exists(), "the keys were deleted");
    fs::remove_dir_all(&base).unwrap();
}
