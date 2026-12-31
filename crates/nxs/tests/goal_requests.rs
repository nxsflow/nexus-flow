//! NXS-430: `nxs goal show <goal>` prints the requests that serve the goal (RFC 0005, "Public
//! surfaces this RFC brings": `requests`, each as RFC 0009's `nxs request list` prints one), of
//! every status, as `Engine::goal` gives them. Markdown names each under "Requests" with its key,
//! title, status and the repositories it goes between.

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
        assert_eq!(out.code, 0, "{args:?}: {}", stdout(&out));
        json(&out)
    }

    /// A new request from `app` to `central-infra` that serves `goal`; returns its key.
    fn request(&self, title: &str, goal: &str) -> String {
        let args = [
            "request",
            "create",
            "--to",
            "central-infra",
            "--title",
            title,
            "--goal",
            goal,
        ];
        self.ok("app", &args)["key"].as_str().unwrap().to_owned()
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn show_prints_the_requests_that_serve_the_goal_as_request_list_prints_them() {
    let group = Group::new("goal-show-requests");
    let goal = group.ok(
        "app",
        &[
            "goal",
            "add",
            "--coordination",
            "--consumer",
            "app",
            "--title",
            "Checkout ships",
        ],
    )["key"]
        .as_str()
        .unwrap()
        .to_owned();
    let open = group.request("Webhook", &goal);
    let declined = group.request("Invoices", &goal);
    group.ok(
        "infra",
        &["request", "decline", &declined, "--reason", "No"],
    );

    let shown = group.ok("app", &["goal", "show", &goal]);
    let listed = group.ok(
        "app",
        &[
            "request", "list", "--status", "open", "--status", "declined",
        ],
    );
    let md = stdout(&group.nxs("app", &["goal", "show", &goal, "--md"]));

    assert_eq!(shown["requests"], listed);
    let keys: Vec<&str> = shown["requests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, [open.as_str(), declined.as_str()]);
    assert!(
        md.ends_with(&format!(
            "## Requests\n\n\
             - {open} · Webhook · open · app → central-infra\n\
             - {declined} · Invoices · declined · app → central-infra\n"
        )),
        "{md}"
    );
}
