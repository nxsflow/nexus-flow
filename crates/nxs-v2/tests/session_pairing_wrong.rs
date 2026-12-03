//! `nxs session complete-pairing` with a wrong response (RFC 0001, "Starting pm"): it fails, and
//! pm stays unpaired, still waiting for the response meant for it. Completing runs as the
//! session, so it reads `NXS_SESSION` and `NXS_DATA_DIR` from the process's environment, which
//! only the one test of this file sets, and only while pm's commands run: every command reads
//! `NXS_SESSION`, and the device's must run as the device.

mod common;

use std::fs;
use std::path::Path;

use common::{json, nxs, options, scratch, stdout};
use nxs_v2::Outcome;

/// Runs `nxs <args>` in `dir` as pm's machine, with the data directory `base/pm-data`.
fn pm(base: &Path, dir: &Path, args: &[&str]) -> Outcome {
    let data = base.join("pm-data");
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    nxs_v2::run(argv, dir, || Ok(options(&data)))
}

/// Runs `nxs <args>` in `dir` as the session `session`, on pm's machine.
fn as_session(base: &Path, dir: &Path, session: &str, args: &[&str]) -> Outcome {
    std::env::set_var("NXS_DATA_DIR", base.join("pm-data"));
    std::env::set_var("NXS_SESSION", session);
    let out = pm(base, dir, args);
    std::env::remove_var("NXS_SESSION");
    std::env::remove_var("NXS_DATA_DIR");
    out
}

#[test]
fn a_wrong_response_fails_and_leaves_pm_unpaired() {
    let base = scratch("session-pairing-wrong");
    let repo = base.join("repo");
    assert_eq!(nxs(&base, &repo, &["init"]).code, 0);
    let start = ["session", "start", "--role", "pm", "--pairing"];
    let ours = json(&pm(&base, &repo, &start));
    let theirs = json(&pm(&base, &repo, &start));
    let request =
        |started: &serde_json::Value| started["pairing_request"].as_str().unwrap().to_owned();
    let response = |request: &str| {
        let paired = json(&nxs(&base, &repo, &["member", "pair", request]));
        paired["response"].as_str().unwrap().to_owned()
    };
    let wrong = response(&request(&theirs));
    let session = ours["session"].as_str().unwrap();

    let refused = as_session(
        &base,
        &repo,
        session,
        &["session", "complete-pairing", &wrong],
    );
    let garbage = as_session(
        &base,
        &repo,
        session,
        &["session", "complete-pairing", "ncdb-pair-1:x"],
    );
    let unpaired = nxs(
        &base,
        &repo,
        &["member", "add", &request(&ours), "--role", "pm"],
    );
    let right = response(&request(&ours));
    let completed = as_session(
        &base,
        &repo,
        session,
        &["session", "complete-pairing", &right],
    );

    for outcome in [&refused, &garbage] {
        assert_eq!(outcome.code, 1, "{}", stdout(outcome));
        let error = &json(outcome)["error"];
        assert_eq!(error["kind"], "validation", "{error}");
        assert!(
            error["msg"]
                .as_str()
                .unwrap()
                .contains("still waits to be paired"),
            "{error}"
        );
    }
    assert_eq!(
        unpaired.code,
        1,
        "an unpaired pm was added: {}",
        stdout(&unpaired)
    );
    assert_eq!(
        completed.code,
        0,
        "pm no longer waits: {}",
        stdout(&completed)
    );
    fs::remove_dir_all(&base).unwrap();
}
