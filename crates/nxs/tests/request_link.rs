//! NXS-162: `nxs request link <request> <ticket>` and `nxs request unlink <ticket>` (RFC 0009,
//! "From a request to tickets", "Public surfaces this RFC brings"). `link` sets the ticket's
//! `request` and prints the ticket as `nxs ticket show` does, whose `request` names the request
//! with its key, `relation` and `status`; when the request names a goal and the ticket serves none,
//! the ticket serves it too. `unlink` clears it. `nxs request show` lists the repository's linked
//! tickets with their "done" and "on main". An unknown ticket is refused with `key_not_found`, an
//! unknown request with `not_found`, and an unlink of a ticket linked to none with `not_found`.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{json, nxs_on, options, scratch, stdout};
use serde_json::{json, Value};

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
            group.ok(folder, &["init"]);
        }
        let created = group.ok(
            "infra",
            &["space", "create-coordination", "--name", "central-infra"],
        );
        let coordination = created["coordination"].as_str().unwrap().to_owned();
        group.ok(
            "app",
            &["space", "join-coordination", &coordination, "--name", "app"],
        );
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

    /// Runs `args` in `folder`, which must succeed; returns what it printed.
    fn ok(&self, folder: &str, args: &[&str]) -> Value {
        let out = self.nxs(folder, args);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)
    }

    /// A new request from `app` to `central-infra`, with `extra` arguments; returns its key.
    fn request(&self, extra: &[&str]) -> String {
        let mut args = vec![
            "request",
            "create",
            "--to",
            "central-infra",
            "--title",
            "Webhook",
        ];
        args.extend_from_slice(extra);
        self.ok("app", &args)["key"].as_str().unwrap().to_owned()
    }

    /// A new ticket in `folder`; returns its key.
    fn ticket(&self, folder: &str, title: &str) -> String {
        let created = self.ok(
            folder,
            &[
                "ticket",
                "create",
                "--type",
                "feature",
                "--title",
                title,
                "--description",
                "Why",
            ],
        );
        created["key"].as_str().unwrap().to_owned()
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn kind(out: &nxs::Outcome) -> String {
    assert_eq!(out.code, 1, "{}", stdout(out));
    json(out)["error"]["kind"].as_str().unwrap().to_owned()
}

#[test]
fn link_prints_the_ticket_as_show_with_the_request_it_waits_for() {
    let group = Group::new("request-link-waits");
    let key = group.request(&[]);
    let request = group.ok("app", &["request", "show", &key]);
    let ticket = group.ticket("app", "Bill through the webhook");

    let linked = group.ok("app", &["request", "link", &key, &ticket]);

    assert_eq!(
        linked["request"],
        json!({"id": request["id"], "key": key, "relation": "waits", "status": "open"})
    );
    assert_eq!(linked, group.ok("app", &["ticket", "show", &ticket]));
    let listed = group.ok("app", &["ticket", "list"]);
    assert_eq!(listed[0]["request"], linked["request"]);
}

#[test]
fn show_of_a_request_lists_the_repositorys_linked_tickets_with_done_and_on_main() {
    let group = Group::new("request-link-show");
    let key = group.request(&[]);
    let serving = group.ticket("infra", "Run the webhook endpoint");
    let other = group.ticket("infra", "Not for the request");

    let linked = group.ok("infra", &["request", "link", &key, &serving]);
    let shown = group.ok("infra", &["request", "show", &key]);
    let asked = group.ok("app", &["request", "show", &key]);

    assert_eq!(linked["request"]["relation"], "serves");
    assert_eq!(
        shown["tickets"],
        json!([{
            "id": linked["id"],
            "title": "Run the webhook endpoint",
            "relation": "serves",
            "done": false,
            "on_main": linked["on_main"],
        }])
    );
    assert_ne!(linked["key"], json!(other));
    assert_eq!(asked["tickets"], json!([]));
}

#[test]
fn link_makes_a_ticket_that_serves_no_goal_serve_the_requests_goal() {
    let group = Group::new("request-link-goal");
    let goal = group.ok(
        "app",
        &[
            "goal",
            "add",
            "--coordination",
            "--consumer",
            "app",
            "--title",
            "Win 20 paying customers",
        ],
    );
    let goal_key = goal["key"].as_str().unwrap();
    let key = group.request(&["--goal", goal_key]);
    let ticket = group.ticket("app", "Bill through the webhook");

    let linked = group.ok("app", &["request", "link", &key, &ticket]);

    let references = linked["references"].as_array().unwrap();
    assert_eq!(references.len(), 1, "{linked}");
    assert_eq!(references[0]["kind"], "serves");
    assert_eq!(references[0]["id"], goal["id"]);
    assert_eq!(
        references[0]["label"],
        format!("{goal_key} Win 20 paying customers")
    );
}

#[test]
fn unlink_clears_the_request_and_a_second_unlink_is_not_found() {
    let group = Group::new("request-unlink");
    let key = group.request(&[]);
    let ticket = group.ticket("app", "Bill through the webhook");
    group.ok("app", &["request", "link", &key, &ticket]);

    let unlinked = group.ok("app", &["request", "unlink", &ticket]);
    let again = group.nxs("app", &["request", "unlink", &ticket]);

    assert_eq!(unlinked["request"], Value::Null);
    assert_eq!(unlinked, group.ok("app", &["ticket", "show", &ticket]));
    assert_eq!(kind(&again), "not_found");
}

#[test]
fn an_unknown_ticket_or_request_is_refused() {
    let group = Group::new("request-link-unknown");
    let key = group.request(&[]);
    let ticket = group.ticket("app", "Bill through the webhook");

    let no_ticket = group.nxs("app", &["request", "link", &key, "zz.99"]);
    let no_request = group.nxs("app", &["request", "link", "zz.99", &ticket]);
    let unlink_unknown = group.nxs("app", &["request", "unlink", "zz.99"]);

    assert_eq!(kind(&no_ticket), "key_not_found");
    assert_eq!(kind(&no_request), "not_found");
    assert_eq!(kind(&unlink_unknown), "key_not_found");
    let shown = group.ok("app", &["ticket", "show", &ticket]);
    assert_eq!(shown["request"], Value::Null);
}

#[test]
fn in_a_terminal_link_and_unlink_print_one_line_each() {
    let group = Group::new("request-link-pretty");
    let key = group.request(&[]);
    let ticket = group.ticket("app", "Bill through the webhook");
    let terminal = nxs::Terminal::new(true, Some(100), |name| {
        (name == "NO_COLOR").then(|| "1".into())
    });
    let on_screen = |args: &[&str]| {
        let out = nxs_on(terminal, &group.base, &group.base.join("app"), args);
        assert_eq!(out.code, 0, "{}", common::stderr(&out));
        stdout(&out)
    };

    let linked = on_screen(&["request", "link", &key, &ticket]);
    let unlinked = on_screen(&["request", "unlink", &ticket]);

    let golden = fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/request-link.pretty"),
    )
    .unwrap()
    .replace("{ticket}", &ticket)
    .replace("{request}", &key);
    assert_eq!(format!("{linked}{unlinked}"), golden);
}

#[test]
fn in_a_terminal_show_names_the_request_a_linked_ticket_has() {
    let group = Group::new("request-link-show-pretty");
    let key = group.request(&[]);
    let ticket = group.ticket("app", "Bill through the webhook");
    let terminal = nxs::Terminal::new(true, Some(100), |name| {
        (name == "NO_COLOR").then(|| "1".into())
    });
    let shown = || {
        let out = nxs_on(
            terminal,
            &group.base,
            &group.base.join("app"),
            &["ticket", "show", &ticket],
        );
        assert_eq!(out.code, 0, "{}", common::stderr(&out));
        stdout(&out)
    };
    let before = shown();
    group.ok("app", &["request", "link", &key, &ticket]);

    let linked = shown();

    assert!(!before.contains("Request"), "{before}");
    assert!(
        linked.lines().any(|l| l == format!("Request  {key}")),
        "{linked}"
    );
}
