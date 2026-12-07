//! `nxs session invitation` prints the invitation of the session `NXS_SESSION` names again
//! (RFC 0001, "Starting pm", "Starting a role session", "Public surfaces this RFC brings"), as
//! `start` or `complete-pairing` printed it: for a role session, and for pm once it is paired. A
//! pm still waiting to be paired is refused, and told to complete the pairing first. It runs as
//! the session, so it reads `NXS_SESSION` and `NXS_DATA_DIR` from the process's environment, which
//! only the one test of this file sets.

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

/// Runs `nxs <args>` in `dir` as the session `session` in the data directory `data`.
fn as_session(base: &Path, dir: &Path, data: &str, session: &str, args: &[&str]) -> Outcome {
    std::env::set_var("NXS_DATA_DIR", base.join(data));
    std::env::set_var("NXS_SESSION", session);
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    let outcome = nxs_v2::run(argv, dir, || Ok(options(&base.join(data))));
    std::env::remove_var("NXS_SESSION");
    std::env::remove_var("NXS_DATA_DIR");
    outcome
}

#[test]
fn session_invitation_prints_the_invitation_again() {
    let base = scratch("session-invitation");
    let repo = base.join("repo");
    assert_eq!(nxs(&base, &repo, &["init"]).code, 0);

    // Without NXS_SESSION there is no session to print the invitation of.
    let unset = nxs(&base, &repo, &["session", "invitation"]);
    assert_eq!(unset.code, 1, "{}", stdout(&unset));
    assert_eq!(json(&unset)["error"]["kind"], "validation");

    // A role session prints what start printed.
    let role = nxs(&base, &repo, &["session", "start"]);
    let role_text = stdout(&role);
    let role = json(&role);
    let session = role["session"].as_str().unwrap();
    let again = as_session(&base, &repo, "data", session, &["session", "invitation"]);
    assert_eq!(again.code, 0, "{}", stdout(&again));
    assert_eq!(stdout(&again), role_text);

    // pm, waiting to be paired, is refused and told to complete the pairing first.
    let started = json(&pm(
        &base,
        &repo,
        &["session", "start", "--role", "pm", "--pairing"],
    ));
    let pm_session = started["session"].as_str().unwrap();
    let waiting = as_session(
        &base,
        &repo,
        "pm-data",
        pm_session,
        &["session", "invitation"],
    );
    assert_eq!(waiting.code, 1, "{}", stdout(&waiting));
    let error = &json(&waiting)["error"];
    assert_eq!(error["kind"], "conflict", "{error}");
    let message = error["msg"].as_str().unwrap();
    assert!(
        message.contains("nxs session complete-pairing"),
        "{message}"
    );

    // Paired, pm prints what complete-pairing printed.
    let request = started["pairing_request"].as_str().unwrap();
    let response = json(&nxs(&base, &repo, &["member", "pair", request]));
    let response = response["response"].as_str().unwrap();
    let completed = as_session(
        &base,
        &repo,
        "pm-data",
        pm_session,
        &["session", "complete-pairing", response],
    );
    assert_eq!(completed.code, 0, "{}", stdout(&completed));
    let paired = as_session(
        &base,
        &repo,
        "pm-data",
        pm_session,
        &["session", "invitation"],
    );
    assert_eq!(paired.code, 0, "{}", stdout(&paired));
    assert_eq!(stdout(&paired), stdout(&completed));
    fs::remove_dir_all(&base).unwrap();
}
