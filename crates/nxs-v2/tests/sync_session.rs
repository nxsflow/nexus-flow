//! `nxs sync` as a session (RFC 0001, "Starting pm", "Sync"; NXS-230, finding F7): a cloud
//! session pairs as pm into the developer's account, the developer adds it, and then
//! `NXS_SESSION=<session> nxs sync --relay <url>` syncs that session's member through the relay,
//! which becomes the session's own, and pulls what the device wrote. The session's machine has no
//! device database, and `nxs sync` never creates one there. A session that is not running is
//! named in the error, which does not send the caller back to the pairing steps.
//!
//! The commands that run as the session read `NXS_SESSION` and `NXS_DATA_DIR` from the process's
//! environment, which only the one test of this file sets.

mod common;

use std::fs;
use std::path::Path;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_seam::testing::relay::Relay;
use nexus_flow_seam::Engine;
use nxs_v2::Outcome;

/// Runs `nxs <args>` in `dir` on the session's machine, with the data directory `base/pm-data`.
fn pm(base: &Path, dir: &Path, args: &[&str]) -> Outcome {
    let data = base.join("pm-data");
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    nxs_v2::run(argv, dir, || Ok(options(&data)))
}

/// Runs `nxs <args>` in `dir` as the session `session`, on the session's machine.
fn as_session(base: &Path, dir: &Path, session: &str, args: &[&str]) -> Outcome {
    std::env::set_var("NXS_DATA_DIR", base.join("pm-data"));
    std::env::set_var("NXS_SESSION", session);
    let out = pm(base, dir, args);
    std::env::remove_var("NXS_SESSION");
    std::env::remove_var("NXS_DATA_DIR");
    out
}

fn ok(out: Outcome) -> serde_json::Value {
    assert_eq!(out.code, 0, "{}", stdout(&out));
    json(&out)
}

#[test]
fn a_paired_pm_session_syncs_through_its_own_relay_and_reads_the_space() {
    let base = scratch("sync-session");
    let repo = base.join("repo");
    ok(nxs(&base, &repo, &["init"]));
    fs::create_dir_all(repo.join("factory/roles")).unwrap();
    fs::write(repo.join("factory/roles/pm.md"), "# Role: pm\n").unwrap();
    let setup = options(&base.join("data"));
    let relay = block_on(Relay::allowing(&setup.data, setup.keys));
    let url = relay.url();
    ok(nxs(
        &base,
        &repo,
        &["sync", "--relay", &url, "--timeout", "30"],
    ));

    // The session pairs as pm, as in the report: session start, member pair, complete-pairing,
    // and the device adds it.
    let started = ok(pm(
        &base,
        &repo,
        &["session", "start", "--role", "pm", "--pairing"],
    ));
    let session = started["session"].as_str().unwrap().to_owned();
    let request = started["pairing_request"].as_str().unwrap();
    let response = ok(nxs(&base, &repo, &["member", "pair", request]))["response"]
        .as_str()
        .unwrap()
        .to_owned();
    let completed = ok(as_session(
        &base,
        &repo,
        &session,
        &["session", "complete-pairing", &response],
    ));
    let invitation = completed["invitation"].as_str().unwrap();
    ok(nxs(
        &base,
        &repo,
        &["member", "add", invitation, "--role", "pm"],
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
            "For pm",
            "--description",
            "Written on the device",
        ],
    ));
    ok(nxs(&base, &repo, &["sync", "--timeout", "30"]));

    // The report's command: it syncs the session, through the relay it names.
    let synced = ok(as_session(
        &base,
        &repo,
        &session,
        &["sync", "--relay", &url, "--timeout", "30"],
    ));
    let status = ok(as_session(&base, &repo, &session, &["sync", "--status"]));

    assert_eq!(synced["relay"], url.as_str(), "{synced}");
    assert_eq!(synced["unconfirmed"], 0, "{synced}");
    assert!(synced["synced_at"].is_string(), "{synced}");
    assert!(synced["member"].is_string(), "{synced}");
    assert_eq!(status["relay"], url.as_str(), "{status}");
    assert_eq!(status["synced_at"], synced["synced_at"], "{status}");
    assert!(
        !base.join("pm-data/device").exists(),
        "nxs sync as a session created a device database on the session's machine"
    );
    assert!(
        !base.join("pm-data/device.toml").exists(),
        "the session's relay was set as the device's"
    );
    std::env::set_var("NXS_DATA_DIR", base.join("pm-data"));
    std::env::set_var("NXS_SESSION", &session);
    let read = block_on(Engine::open(&repo)).map(|engine| {
        let key = created["key"].as_str().unwrap();
        block_on(engine.ticket(key)).map(|t| t.title)
    });
    std::env::remove_var("NXS_SESSION");
    std::env::remove_var("NXS_DATA_DIR");
    assert_eq!(
        read.unwrap().unwrap(),
        "For pm",
        "the session reads the device's ticket after it synced"
    );

    // A session that is not running is named, and the pairing steps are not offered.
    let gone = as_session(
        &base,
        &repo,
        "0123456789abcdef",
        &["sync", "--timeout", "1"],
    );
    assert_eq!(gone.code, 1, "{}", stdout(&gone));
    let msg = json(&gone)["error"]["msg"].as_str().unwrap().to_owned();
    assert!(msg.contains("0123456789abcdef"), "{msg}");
    assert!(!msg.contains("pairing"), "{msg}");
    assert!(!base.join("pm-data/device").exists(), "{msg}");
    fs::remove_dir_all(&base).unwrap();
}
