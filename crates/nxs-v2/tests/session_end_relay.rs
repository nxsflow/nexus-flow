//! `nxs session end --timeout <seconds>` as a session with a relay of its own (RFC 0001, "Ending
//! a session's member"; NXS-310): pm's session leaves the spaces it holds, waits until its relay
//! confirmed the leaving, and deletes its database and keys; the device then no longer lists it.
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
fn session_end_leaves_the_spaces_and_waits_until_its_relay_confirmed() {
    let base = scratch("session-end-relay");
    let repo = base.join("repo");
    ok(nxs(&base, &repo, &["init"]));
    let setup = options(&base.join("data"));
    let relay = block_on(Relay::allowing(&setup.data, setup.keys));
    let (session, member) = paired_pm(&base, &repo, &relay);

    let ended = ok(as_session(
        &base,
        &repo,
        &session,
        &["session", "end", "--timeout", "30"],
    ));

    assert_eq!(ended, serde_json::json!({ "session": session }));
    assert!(!base.join("pm-data/sessions").join(&session).exists());
    ok(nxs(&base, &repo, &["sync", "--timeout", "30"]));
    let listed = ok(nxs(&base, &repo, &["member", "list"]));
    assert!(
        !listed.to_string().contains(&member),
        "the device still lists pm's member: {listed}"
    );
    fs::remove_dir_all(&base).unwrap();
}
