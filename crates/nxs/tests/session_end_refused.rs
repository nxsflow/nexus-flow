//! `nxs session end` as a session whose relay refused its writes (NXS-477): it refuses with
//! `refused`, names each refused change and the way out, and keeps the session. With
//! `--discard-refused` in a terminal it asks before it drops them: any answer but `yes` keeps the
//! session, and `yes` deletes it.
//!
//! The commands that run as the session read `NXS_SESSION` and `NXS_DATA_DIR` from the process's
//! environment, which only the one test of this file sets.

mod common;

use std::fs;
use std::path::Path;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_facade::testing::relay::Relay;
use nexus_flow_facade::{set_session_relay, RelayUrl, SessionId};
use nxs::Outcome;

/// Runs `nxs <args>` in `dir` as the session `session`, on the session's machine, with the data
/// directory `base/pm-data`.
fn as_session(base: &Path, dir: &Path, session: &str, args: &[&str]) -> Outcome {
    let data = base.join("pm-data");
    std::env::set_var("NXS_DATA_DIR", &data);
    std::env::set_var("NXS_SESSION", session);
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    let out = nxs::run(argv, dir, || Ok(options(&data)));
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
    let started = ok(nxs::run(argv, repo, || Ok(options(&data))));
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

/// Moves the session's relay to one that refuses every space it never knew, so the session's
/// leaving and every later write are refused.
fn refuse(base: &Path, session: &str, refusing: &Relay) {
    let session: SessionId = session.parse().unwrap();
    let url: RelayUrl = refusing.url().parse().unwrap();
    set_session_relay(&options(&base.join("pm-data")), &session, &url).unwrap();
}

/// Runs `nxs <args>` as the session in a terminal, which answers its question with `answer`.
fn in_terminal(base: &Path, dir: &Path, session: &str, args: &[&str], answer: &str) -> Outcome {
    let data = base.join("pm-data");
    std::env::set_var("NXS_DATA_DIR", &data);
    std::env::set_var("NXS_SESSION", session);
    let terminal = nxs::Terminal::new(true, Some(100), |_| None);
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    let mut stdin = answer.as_bytes();
    let out = nxs::run_in_with_stdin(terminal, argv, dir, || Ok(options(&data)), &mut stdin);
    std::env::remove_var("NXS_SESSION");
    std::env::remove_var("NXS_DATA_DIR");
    out
}

#[test]
fn a_refused_session_ends_only_once_the_person_confirms_dropping_its_refused_changes() {
    let base = scratch("session-end-refused");
    let repo = base.join("repo");
    ok(nxs(&base, &repo, &["init"]));
    let setup = options(&base.join("data"));
    let relay = block_on(Relay::allowing(&setup.data, setup.keys));
    let (session, _) = paired_pm(&base, &repo, &relay);
    let refusing = Relay::refusing();
    refuse(&base, &session, &refusing);
    let folder = base.join("pm-data/sessions").join(&session);
    let end = ["session", "end", "--timeout", "10"];
    let discard = ["session", "end", "--discard-refused", "--timeout", "10"];

    let refused = as_session(&base, &repo, &session, &end);
    let declined = in_terminal(&base, &repo, &session, &discard, "no\n");
    let kept = folder.exists();
    let confirmed = in_terminal(&base, &repo, &session, &discard, "yes\n");

    assert_eq!(refused.code, 1, "{}", stdout(&refused));
    let error = &json(&refused)["error"];
    assert_eq!(error["kind"], "refused", "{error}");
    let msg = error["msg"].as_str().unwrap();
    assert!(msg.contains("nxs session end --discard-refused"), "{msg}");
    assert_eq!(declined.code, 1, "{}", stdout(&declined));
    assert!(
        stdout(&declined).contains("yes"),
        "no question: {}",
        stdout(&declined)
    );
    assert!(kept, "the session ended although the person declined");
    assert_eq!(confirmed.code, 0, "{}", stdout(&confirmed));
    assert!(!folder.exists(), "the database and keys were kept");
    fs::remove_dir_all(&base).unwrap();
}
