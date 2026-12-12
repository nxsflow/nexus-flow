//! `nxs session start` and `nxs session end` (RFC 0001, "Starting a role session", "Ending a
//! session's member", "Public surfaces this RFC brings"): `start` prints `session`, `member` and
//! `invitation`, and the session it starts runs, as `Engine::session_start` leaves it; `end` ends
//! the session `NXS_SESSION` names, and refuses without one. Ending a session through
//! `NXS_SESSION` sets the process's environment, so it has a file of its own
//! (`tests/session_end.rs`).

mod common;

use std::fs;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_facade::Engine;

#[test]
fn session_start_prints_the_session_its_member_and_its_invitation() {
    let base = scratch("session-start");
    let repo = base.join("repo");
    assert_eq!(nxs(&base, &repo, &["init"]).code, 0);

    let outcome = nxs(&base, &repo, &["session", "start"]);

    assert_eq!(outcome.code, 0, "{}", stdout(&outcome));
    let printed = json(&outcome);
    assert_eq!(printed.as_object().unwrap().len(), 3, "{printed}");
    let text = stdout(&outcome);
    let at = |field: &str| text.find(&format!("\"{field}\":")).unwrap();
    assert!(
        at("session") < at("member") && at("member") < at("invitation"),
        "{text}"
    );
    assert_eq!(
        printed["member"].as_str().map(str::len),
        Some(64),
        "the session's member id (R16): {printed}"
    );
    let invitation = printed["invitation"].as_str().unwrap();
    assert!(invitation.starts_with("ncdb-invite-1:"), "{invitation}");
    let session = printed["session"].as_str().unwrap();
    let engine = block_on(Engine::open_with(&repo, options(&base.join("data")))).unwrap();
    assert!(
        block_on(engine.as_session(session.parse().unwrap())).is_ok(),
        "the session nxs started does not run"
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn session_start_and_engine_session_start_leave_the_same_files() {
    let base = scratch("session-start-parity");
    let repo = base.join("repo");
    assert_eq!(nxs(&base, &repo, &["init"]).code, 0);

    let cli = json(&nxs(&base, &repo, &["session", "start"]));
    let lib = block_on(Engine::session_start_with(
        &repo,
        options(&base.join("data")),
    ))
    .unwrap();

    let listing = |session: &str| {
        let folder = base.join("data/sessions").join(session);
        let mut names: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    };
    assert_eq!(
        listing(cli["session"].as_str().unwrap()),
        listing(lib.session.as_str())
    );
    assert_eq!(cli["member"].as_str().map(str::len), Some(64), "{cli}");
    assert_eq!(lib.member.as_deref().map(str::len), Some(64));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn session_start_in_markdown_names_the_session_and_the_invitation() {
    let base = scratch("session-start-md");
    let repo = base.join("repo");
    assert_eq!(nxs(&base, &repo, &["init"]).code, 0);

    let outcome = nxs(&base, &repo, &["session", "start", "--md"]);

    assert_eq!(outcome.code, 0);
    let text = stdout(&outcome);
    assert!(text.contains("ncdb-invite-1:"), "{text}");
    assert!(text.contains("NXS_SESSION="), "{text}");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn session_end_without_nxs_session_is_refused() {
    let base = scratch("session-end-unset");
    let repo = base.join("repo");
    assert_eq!(nxs(&base, &repo, &["init"]).code, 0);

    let outcome = nxs(&base, &repo, &["session", "end"]);

    assert_eq!(outcome.code, 1);
    let error = &json(&outcome)["error"];
    assert_eq!(error["kind"], "validation");
    assert!(
        error["msg"].as_str().unwrap().contains("NXS_SESSION"),
        "{error}"
    );
    assert!(base.join("data/device").exists());
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn session_start_pairing_without_role_pm_is_refused() {
    let base = scratch("session-start-pairing-flags");
    let repo = base.join("repo");
    assert_eq!(nxs(&base, &repo, &["init"]).code, 0);

    for args in [
        &["session", "start", "--pairing"][..],
        &["session", "start", "--role", "pm"][..],
        &["session", "start", "--role", "coder", "--pairing"][..],
    ] {
        let outcome = nxs(&base, &repo, args);

        assert_eq!(outcome.code, 1, "{args:?}: {}", stdout(&outcome));
        assert_eq!(json(&outcome)["error"]["kind"], "validation", "{args:?}");
    }
    assert!(
        !base.join("data/sessions").exists(),
        "a session was started"
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn member_pair_refuses_what_is_no_pairing_request() {
    let base = scratch("member-pair-garbage");
    let repo = base.join("repo");
    assert_eq!(nxs(&base, &repo, &["init"]).code, 0);

    let outcome = nxs(&base, &repo, &["member", "pair", "ncdb-invite-1:x"]);

    assert_eq!(outcome.code, 1, "{}", stdout(&outcome));
    assert_eq!(json(&outcome)["error"]["kind"], "validation");
    fs::remove_dir_all(&base).unwrap();
}
