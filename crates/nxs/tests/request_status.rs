//! NXS-161: `nxs request accept`, `decline`, `done` and `reopen` (RFC 0009, "Status", "Public
//! surfaces this RFC brings"). Each acts for the repository `nexus-flow.toml` names, moves the
//! request by `nxs`'s rule and prints it as `nxs request show` does, with the thread entry of kind
//! `status` the move wrote. A move the rule has no row for, or one the other side takes, is refused
//! with `request_transition_not_allowed`, naming the request's status and the transition; a
//! decline or a reopen without a reason with `validation`. A refusal writes nothing.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{json, options, scratch, stdout};
use serde_json::Value;

/// Two repositories of one group, run by the device of `data/`: `infra`, named `central-infra`,
/// which created the coordination space, and `app`, which joined it and asks `central-infra`.
struct Group {
    base: PathBuf,
}

impl Group {
    fn new(test: &str) -> Group {
        let group = Group {
            base: scratch(test),
        };
        for folder in ["infra", "app"] {
            fs::create_dir_all(group.base.join(folder)).unwrap();
            let out = group.nxs(folder, &["init"]);
            assert_eq!(out.code, 0, "{}", stdout(&out));
        }
        let created = group.nxs(
            "infra",
            &["space", "create-coordination", "--name", "central-infra"],
        );
        let coordination = json(&created)["coordination"].as_str().unwrap().to_owned();
        let joined = group.nxs(
            "app",
            &["space", "join-coordination", &coordination, "--name", "app"],
        );
        assert_eq!(joined.code, 0, "{}", stdout(&joined));
        group
    }

    fn nxs(&self, folder: &str, args: &[&str]) -> nxs::Outcome {
        let data = self.base.join("data");
        let argv = std::iter::once("nxs").chain(args.iter().copied());
        nxs::run_with_stdin(
            argv,
            &self.base.join(folder),
            || Ok(options(&data)),
            &mut "".as_bytes(),
        )
    }

    /// A new request from `app` to `central-infra`; returns its key.
    fn request(&self) -> String {
        let out = self.nxs(
            "app",
            &[
                "request",
                "create",
                "--to",
                "central-infra",
                "--title",
                "Webhook",
            ],
        );
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)["key"].as_str().unwrap().to_owned()
    }

    fn show(&self, folder: &str, key: &str) -> Value {
        json(&self.nxs(folder, &["request", "show", key]))
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn error(out: &nxs::Outcome) -> (String, String) {
    assert_eq!(out.code, 1, "{}", stdout(out));
    let error = &json(out)["error"];
    (
        error["kind"].as_str().unwrap().to_owned(),
        error["msg"].as_str().unwrap().to_owned(),
    )
}

#[test]
fn each_verb_moves_the_request_and_prints_it_as_show_with_its_status_entry() {
    let group = Group::new("request-verbs");
    let key = group.request();

    let accepted = group.nxs("infra", &["request", "accept", &key, "--comment", "On it"]);
    let done = group.nxs("infra", &["request", "done", &key]);
    let reopened = group.nxs(
        "app",
        &["request", "reopen", &key, "--reason", "Refunds are missing"],
    );
    let declined = group.nxs(
        "infra",
        &["request", "decline", &key, "--reason", "Out of scope"],
    );

    let mut statuses = Vec::new();
    for (out, folder, status, body) in [
        (&accepted, "infra", "accepted", "On it"),
        (&done, "infra", "done", ""),
        (&reopened, "app", "open", "Refunds are missing"),
        (&declined, "infra", "declined", "Out of scope"),
    ] {
        assert_eq!(out.code, 0, "{}", stdout(out));
        let printed = json(out);
        assert_eq!(printed["status"], status);
        let entry = printed["thread"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .clone();
        assert_eq!(entry["kind"], "status");
        assert_eq!(entry["status"], status);
        assert_eq!(entry["body"], body);
        statuses.push(printed["status"].clone());
        if folder == "infra" {
            assert_eq!(printed["direction"], "incoming");
        }
    }
    let shown = group.show("infra", &key);
    assert_eq!(json(&declined), shown);
    assert_eq!(shown["thread"].as_array().unwrap().len(), 4);
    assert_eq!(shown["comments"], 0);
    assert_eq!(statuses, ["accepted", "done", "open", "declined"]);
}

#[test]
fn a_move_the_rule_has_no_row_for_is_request_transition_not_allowed_and_writes_nothing() {
    let group = Group::new("request-not-allowed");
    let key = group.request();
    let before = group.show("infra", &key);

    let done = group.nxs("infra", &["request", "done", &key]);
    let reopen = group.nxs("app", &["request", "reopen", &key, "--reason", "Again"]);
    let by_asking = group.nxs("app", &["request", "accept", &key]);

    let (kind, msg) = error(&done);
    assert_eq!(kind, "request_transition_not_allowed");
    assert!(msg.contains("open") && msg.contains("done"), "{msg}");
    let (kind, msg) = error(&reopen);
    assert_eq!(kind, "request_transition_not_allowed");
    assert!(msg.contains("open") && msg.contains("reopen"), "{msg}");
    let (kind, msg) = error(&by_asking);
    assert_eq!(kind, "request_transition_not_allowed");
    assert!(
        msg.contains("receiving") && msg.contains("accept") && msg.contains("open"),
        "{msg}"
    );
    assert_eq!(group.show("infra", &key), before);
}

#[test]
fn a_decline_or_a_reopen_without_a_reason_is_validation_and_writes_nothing() {
    let group = Group::new("request-no-reason");
    let key = group.request();
    let before = group.show("infra", &key);

    let runs = [
        group.nxs("infra", &["request", "decline", &key]),
        group.nxs("infra", &["request", "decline", &key, "--reason", " "]),
        group.nxs("app", &["request", "reopen", &key]),
        group.nxs("app", &["request", "reopen", &key, "--reason", ""]),
    ];

    for out in runs {
        let (kind, msg) = error(&out);
        assert_eq!(kind, "validation", "{msg}");
        assert!(msg.contains("reason"), "{msg}");
    }
    assert_eq!(group.show("infra", &key), before);
}

#[test]
fn a_repository_that_left_the_coordination_no_longer_changes_its_requests() {
    let group = Group::new("request-left-asked");
    let open = group.request();
    let accepted = group.request();
    let out = group.nxs("infra", &["request", "accept", &accepted]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    let before = [group.show("app", &open), group.show("app", &accepted)];
    let left = group.nxs("infra", &["space", "leave-coordination"]);
    assert_eq!(left.code, 0, "{}", stdout(&left));

    for args in [
        vec!["request", "accept", open.as_str()],
        vec![
            "request",
            "decline",
            open.as_str(),
            "--reason",
            "Out of scope.",
        ],
        vec!["request", "done", accepted.as_str()],
        vec!["request", "comment", open.as_str(), "--body", "Still here?"],
    ] {
        let (kind, msg) = error(&group.nxs("infra", &args));
        // The checkout that left names no coordination space any more, so it reaches none.
        assert_eq!(kind, "validation", "{args:?}: {msg}");
    }

    let after = [group.show("app", &open), group.show("app", &accepted)];
    for (before, after) in before.iter().zip(&after) {
        assert_eq!(before["status"], after["status"]);
        assert_eq!(before["thread"], after["thread"]);
    }
}

#[test]
fn a_repository_that_left_the_coordination_no_longer_reopens_comments_or_asks() {
    let group = Group::new("request-left-asking");
    let declined = group.request();
    let out = group.nxs(
        "infra",
        &["request", "decline", &declined, "--reason", "No"],
    );
    assert_eq!(out.code, 0, "{}", stdout(&out));
    let before = group.show("infra", &declined);
    let left = group.nxs("app", &["space", "leave-coordination"]);
    assert_eq!(left.code, 0, "{}", stdout(&left));

    for args in [
        vec![
            "request",
            "reopen",
            declined.as_str(),
            "--reason",
            "Refunds.",
        ],
        vec!["request", "comment", declined.as_str(), "--body", "Please."],
        vec![
            "request",
            "create",
            "--to",
            "central-infra",
            "--title",
            "More",
        ],
    ] {
        let (kind, msg) = error(&group.nxs("app", &args));
        assert_eq!(kind, "validation", "{args:?}: {msg}");
    }

    let after = group.show("infra", &declined);
    assert_eq!(before["status"], after["status"]);
    assert_eq!(before["thread"], after["thread"]);
    let listed = json(&group.nxs("infra", &["request", "list", "--all"]));
    assert_eq!(
        listed.as_array().map(Vec::len),
        Some(0),
        "declined, and nothing new: {listed}"
    );
}
