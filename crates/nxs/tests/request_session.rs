//! NXS-160, NXS-161, NXS-162: a role session running any `nxs request` command is refused with `forbidden` (RFC
//! 0009, "Members and roles"): the request commands run as the session `NXS_SESSION` names, and
//! a role session is not a member of the coordination space. A session's database is found in
//! the data directory `NXS_DATA_DIR` names, as for `nxs session end`. This file's one test sets the
//! process's environment, so no other test reads it while it changes.

mod common;

use std::fs;

use common::{json, nxs, scratch, stdout};

#[test]
fn a_role_session_running_any_request_command_is_refused_with_forbidden() {
    let base = scratch("request-session");
    let repo = base.join("repo");
    assert_eq!(nxs(&base, &repo, &["init"]).code, 0);
    let created = nxs(
        &base,
        &repo,
        &["space", "create-coordination", "--name", "app"],
    );
    assert_eq!(created.code, 0, "{}", stdout(&created));
    let made = nxs(
        &base,
        &repo,
        &["request", "create", "--to", "app", "--title", "Webhook"],
    );
    assert_eq!(made.code, 0, "{}", stdout(&made));
    let key = json(&made)["key"].as_str().unwrap().to_owned();
    let started = json(&nxs(&base, &repo, &["session", "start"]));
    let session = started["session"].as_str().unwrap().to_owned();
    std::env::set_var("NXS_DATA_DIR", base.join("data"));
    std::env::set_var("NXS_SESSION", &session);

    let runs = [
        nxs(
            &base,
            &repo,
            &["request", "create", "--to", "app", "--title", "More"],
        ),
        nxs(&base, &repo, &["request", "list"]),
        nxs(&base, &repo, &["request", "show", &key]),
        nxs(&base, &repo, &["request", "comment", &key, "--body", "Hi"]),
        nxs(&base, &repo, &["request", "accept", &key]),
        nxs(
            &base,
            &repo,
            &["request", "decline", &key, "--reason", "No"],
        ),
        nxs(&base, &repo, &["request", "done", &key]),
        nxs(
            &base,
            &repo,
            &["request", "reopen", &key, "--reason", "Again"],
        ),
        nxs(&base, &repo, &["request", "link", &key, "ka.1"]),
        nxs(&base, &repo, &["request", "unlink", "ka.1"]),
    ];
    std::env::remove_var("NXS_SESSION");
    std::env::remove_var("NXS_DATA_DIR");

    for out in runs {
        assert_eq!(out.code, 1, "{}", stdout(&out));
        let error = &json(&out)["error"];
        assert_eq!(error["kind"], "forbidden", "{error}");
        assert!(
            error["msg"].as_str().unwrap().contains("role session"),
            "{error}"
        );
    }
    fs::remove_dir_all(&base).unwrap();
}
