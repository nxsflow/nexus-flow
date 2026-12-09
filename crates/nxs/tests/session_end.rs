//! `nxs session end` ends the session `NXS_SESSION` names (RFC 0001, "Ending a session's
//! member"): it deletes the session's database and key file, and the session no longer runs. It
//! runs as the session, so it reads the data directory and the session from the process's
//! environment, which only the one test of this file sets.

mod common;

use std::fs;

use common::{json, nxs, scratch, stdout};

#[test]
fn session_end_ends_the_session_nxs_session_names() {
    let base = scratch("session-end");
    let repo = base.join("repo");
    assert_eq!(nxs(&base, &repo, &["init"]).code, 0);
    let started = json(&nxs(&base, &repo, &["session", "start"]));
    let session = started["session"].as_str().unwrap().to_owned();
    std::env::set_var("NXS_DATA_DIR", base.join("data"));
    std::env::set_var("NXS_SESSION", &session);

    let ended = nxs(&base, &repo, &["session", "end"]);
    let again = nxs(&base, &repo, &["session", "end"]);

    assert_eq!(ended.code, 0, "{}", stdout(&ended));
    assert_eq!(json(&ended), serde_json::json!({ "session": session }));
    assert!(!base.join("data/sessions").join(&session).exists());
    assert_eq!(again.code, 1);
    let error = &json(&again)["error"];
    assert_eq!(error["kind"], "validation");
    assert!(
        error["msg"].as_str().unwrap().contains("not running"),
        "{error}"
    );
    std::env::remove_var("NXS_SESSION");
    std::env::remove_var("NXS_DATA_DIR");
    fs::remove_dir_all(&base).unwrap();
}
