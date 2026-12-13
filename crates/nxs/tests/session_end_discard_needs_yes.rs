//! `nxs session end --discard-refused` drops the session's refused changes for good, so it asks
//! twice (NXS-477): in a terminal it asks again before it drops anything, and with `--json` or
//! without a terminal, where it cannot ask, it needs `--yes` as well. Without it, it refuses with
//! `validation` before it opens the session, which stays.
//!
//! The command runs as the session, so it reads `NXS_SESSION` and `NXS_DATA_DIR` from the
//! process's environment, which only the one test of this file sets.

mod common;

use std::fs;

use common::{json, nxs, nxs_on, scratch, stdout};

#[test]
fn discard_refused_without_yes_refuses_where_it_cannot_ask() {
    let base = scratch("session-end-discard-needs-yes");
    let repo = base.join("repo");
    assert_eq!(nxs(&base, &repo, &["init"]).code, 0);
    let started = json(&nxs(&base, &repo, &["session", "start"]));
    let session = started["session"].as_str().unwrap().to_owned();
    std::env::set_var("NXS_DATA_DIR", base.join("data"));
    std::env::set_var("NXS_SESSION", &session);
    let terminal = nxs::Terminal::new(true, Some(100), |_| None);

    let piped = nxs(&base, &repo, &["session", "end", "--discard-refused"]);
    let json_in_terminal = nxs_on(
        terminal,
        &base,
        &repo,
        &["session", "end", "--discard-refused", "--json"],
    );
    let yes_alone = nxs(&base, &repo, &["session", "end", "--yes"]);

    for refused in [&piped, &json_in_terminal] {
        assert_eq!(refused.code, 1, "{}", stdout(refused));
        let error = &json(refused)["error"];
        assert_eq!(error["kind"], "validation", "{error}");
        assert!(error["msg"].as_str().unwrap().contains("--yes"), "{error}");
    }
    assert_ne!(yes_alone.code, 0, "{}", stdout(&yes_alone));
    assert!(
        base.join("data/sessions").join(&session).exists(),
        "the session was ended"
    );
    std::env::remove_var("NXS_SESSION");
    std::env::remove_var("NXS_DATA_DIR");
    fs::remove_dir_all(&base).unwrap();
}
