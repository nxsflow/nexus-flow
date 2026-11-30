//! Pairing pm into a test account, end to end (RFC 0001, "Starting pm", "Public surfaces this RFC
//! brings"): the pm session runs `nxs session start --role pm --pairing` on a machine of its own
//! and prints its `pairing_request`; the developer's device runs `nxs member pair <request>` and
//! prints the `response`; pm runs `nxs session complete-pairing <response>` and prints its
//! invitation, now certified by the account; the device adds pm as admin with `nxs member add
//! --role pm`. pm holds a certificate, never the account key. Completing runs as the session, so
//! it reads `NXS_SESSION` and `NXS_DATA_DIR` from the process's environment, which only the one
//! test of this file sets.

mod common;

use std::fs;
use std::path::Path;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_seam::{Engine, Error, MemberError};
use nxs_v2::Outcome;

/// Runs `nxs <args>` in `dir` as pm's machine, with the data directory `base/pm-data`.
fn pm(base: &Path, dir: &Path, args: &[&str]) -> Outcome {
    let data = base.join("pm-data");
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    nxs_v2::run(argv, dir, || Ok(options(&data)))
}

#[test]
fn pm_is_paired_into_the_account_and_added_as_admin() {
    let base = scratch("session-pairing");
    let repo = base.join("repo");
    assert_eq!(nxs(&base, &repo, &["init"]).code, 0);

    let started = pm(
        &base,
        &repo,
        &["session", "start", "--role", "pm", "--pairing"],
    );
    assert_eq!(started.code, 0, "{}", stdout(&started));
    let started = json(&started);
    assert_eq!(
        started.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["member", "pairing_request", "session"],
        "{started}"
    );
    assert_eq!(
        started["member"].as_str().map(str::len),
        Some(64),
        "pm's member id (R16): {started}"
    );
    let request = started["pairing_request"].as_str().unwrap();
    let session = started["session"].as_str().unwrap().to_owned();

    let paired = nxs(&base, &repo, &["member", "pair", request]);
    assert_eq!(paired.code, 0, "{}", stdout(&paired));
    let paired = json(&paired);
    assert_eq!(paired.as_object().unwrap().len(), 1, "{paired}");
    let response = paired["response"].as_str().unwrap();
    assert!(response.starts_with("ncdb-pair-1:"), "{response}");

    std::env::set_var("NXS_DATA_DIR", base.join("pm-data"));
    std::env::set_var("NXS_SESSION", &session);
    let completed = pm(&base, &repo, &["session", "complete-pairing", response]);
    std::env::remove_var("NXS_SESSION");
    std::env::remove_var("NXS_DATA_DIR");
    assert_eq!(completed.code, 0, "{}", stdout(&completed));
    let completed = json(&completed);
    assert_eq!(completed["session"], session.as_str());
    assert_eq!(completed["member"], started["member"]);
    let invitation = completed["invitation"].as_str().unwrap();
    assert!(invitation.starts_with("ncdb-invite-1:"), "{invitation}");

    let added = nxs(&base, &repo, &["member", "add", invitation, "--role", "pm"]);
    assert_eq!(added.code, 0, "{}", stdout(&added));
    let added = json(&added);
    assert_eq!(added["kind"], "agent");
    assert_eq!(added["role"], "pm");
    assert_eq!(added["member"], completed["member"]);
    let listed = json(&nxs(&base, &repo, &["member", "list"]));
    let rows = listed.as_array().unwrap();
    let owner = rows.iter().find(|row| row["kind"] == "device").unwrap();
    assert_eq!(
        owner["account"], added["account"],
        "pm acts for the account"
    );

    // pm holds a certificate, not the account key: it pairs nobody.
    let other = json(&pm(
        &base,
        &repo,
        &["session", "start", "--role", "pm", "--pairing"],
    ));
    let engine = block_on(Engine::open_with(&repo, options(&base.join("pm-data")))).unwrap();
    let engine = block_on(engine.as_session(session.parse().unwrap())).unwrap();
    let refused = block_on(engine.member_pair(other["pairing_request"].as_str().unwrap()));
    assert!(
        matches!(refused, Err(Error::Member(MemberError::NotAllowed { .. }))),
        "pm paired an agent, so it holds the account key: {refused:?}"
    );
    fs::remove_dir_all(&base).unwrap();
}
