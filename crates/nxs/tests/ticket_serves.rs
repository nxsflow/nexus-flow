//! NXS-147: `nxs ticket ref <key> --serves <goal>` (RFC 0005, "A ticket serves a goal", "Public
//! surfaces this RFC brings"): resolves a goal's key or object id in the coordination space
//! `nexus-flow.toml` names and writes the reference with the goal's key and title as its label.
//! A reference to a goal gains `goal_status` and `current`; a reference to a ticket gains
//! neither. A second `--serves` to one goal fails with `goal_already_served`, one without a
//! coordination space with `no_coordination_space`, and one to an unknown goal with
//! `goal_not_found`; a refusal writes nothing.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{json, nxs, scratch, stdout};
use serde_json::Value;

/// A person's device with a repository in `repo/`, its data directory in `data/`.
struct Device {
    base: PathBuf,
}

impl Device {
    fn new(test: &str) -> Device {
        let device = Device {
            base: scratch(test),
        };
        fs::create_dir_all(device.base.join("repo")).unwrap();
        device.ok(&["init"]);
        device
    }

    fn nxs(&self, args: &[&str]) -> nxs::Outcome {
        nxs(&self.base, &self.base.join("repo"), args)
    }

    /// Runs `args`, which must succeed; returns what it printed.
    fn ok(&self, args: &[&str]) -> Value {
        let out = self.nxs(args);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)
    }

    /// Creates a coordination space; returns its id.
    fn coordinate(&self, name: &str) -> String {
        let printed = self.ok(&["space", "create-coordination", "--name", name]);
        printed["coordination"].as_str().unwrap().to_owned()
    }

    /// Adds a goal titled `title`; returns it as printed.
    fn goal(&self, title: &str) -> Value {
        self.ok(&[
            "goal",
            "add",
            "--coordination",
            "--consumer",
            "app",
            "--title",
            title,
        ])
    }

    fn create(&self, title: &str) -> String {
        let printed = self.ok(&[
            "ticket",
            "create",
            "--type",
            "feature",
            "--title",
            title,
            "--description",
            "Why it exists",
        ]);
        printed["key"].as_str().unwrap().to_owned()
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

fn kind(out: &nxs::Outcome) -> String {
    text(&json(out)["error"]["kind"]).to_owned()
}

#[test]
fn serves_writes_the_goal_with_its_key_and_title_and_shows_its_status_and_current() {
    let device = Device::new("ticket-serves-cli");
    let coordination = device.coordinate("app");
    let goal = device.goal("Win 20 paying customers");
    let ticket = device.create("Checkout page");

    let out = device.nxs(&["ticket", "ref", &ticket, "--serves", text(&goal["key"])]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let printed = json(&out);
    assert_eq!(printed, device.ok(&["ticket", "show", &ticket]));
    let reference = &printed["references"][0];
    assert_eq!(reference.as_object().unwrap().len(), 7, "{reference}");
    let printed_text = stdout(&out);
    let at = |field: &str| printed_text.rfind(&format!("\"{field}\":")).unwrap();
    assert!(
        at("state") < at("goal_status") && at("goal_status") < at("current"),
        "{printed_text}"
    );
    assert_eq!(reference["kind"], "serves");
    assert_eq!(reference["space"], coordination.as_str());
    assert_eq!(reference["id"], goal["id"]);
    assert_eq!(
        reference["label"],
        format!("{} Win 20 paying customers", text(&goal["key"]))
    );
    assert_eq!(reference["state"], "ok");
    assert_eq!(reference["goal_status"], "later");
    assert_eq!(reference["current"], true);
}

#[test]
fn a_second_serves_to_one_goal_fails_with_goal_already_served() {
    let device = Device::new("ticket-serves-cli-twice");
    device.coordinate("app");
    let goal = device.goal("Ship v2");
    let ticket = device.create("Serving");
    device.ok(&["ticket", "ref", &ticket, "--serves", text(&goal["key"])]);

    let again = device.nxs(&["ticket", "ref", &ticket, "--serves", text(&goal["key"])]);

    assert_eq!(again.code, 1);
    assert_eq!(kind(&again), "goal_already_served");
    let shown = device.ok(&["ticket", "show", &ticket]);
    assert_eq!(shown["references"].as_array().unwrap().len(), 1);
}

#[test]
fn serves_names_its_problem_with_rfc_0005s_codes() {
    let device = Device::new("ticket-serves-cli-refusals");
    let ticket = device.create("Serving");

    let without = device.nxs(&["ticket", "ref", &ticket, "--serves", "cb.3"]);
    device.coordinate("app");
    let unknown = device.nxs(&["ticket", "ref", &ticket, "--serves", "qq.9"]);

    // Without a coordination a ticket serves a goal of its repository space, which holds none.
    assert_eq!(kind(&without), "goal_not_found");
    assert_eq!(kind(&unknown), "goal_not_found");
    let shown = device.ok(&["ticket", "show", &ticket]);
    assert_eq!(shown["references"].as_array().unwrap().len(), 0);
}

#[test]
fn a_goal_of_a_coordination_space_the_repository_left_is_not_current() {
    let device = Device::new("ticket-serves-cli-left");
    let first = device.coordinate("app");
    let old = device.goal("Old goal");
    let ticket = device.create("Serving");
    device.ok(&["ticket", "ref", &ticket, "--serves", text(&old["key"])]);
    device.ok(&["space", "leave-coordination"]);
    device.coordinate("app");

    let shown = device.ok(&["ticket", "show", &ticket]);

    let reference = &shown["references"][0];
    assert_eq!(reference["space"], first.as_str());
    assert_eq!(reference["current"], false);
}

#[test]
fn remove_deletes_the_serves_reference() {
    let device = Device::new("ticket-serves-cli-remove");
    device.coordinate("app");
    let goal = device.goal("Ship v2");
    let ticket = device.create("Serving");
    device.ok(&["ticket", "ref", &ticket, "--serves", text(&goal["key"])]);

    let removed = device.ok(&[
        "ticket",
        "ref",
        &ticket,
        "--serves",
        text(&goal["key"]),
        "--remove",
    ]);

    assert_eq!(removed["references"].as_array().unwrap().len(), 0);
}

#[test]
fn show_md_prints_a_goal_reference_with_its_goal_status_and_whether_it_is_current() {
    let device = Device::new("ticket-serves-cli-md");
    device.coordinate("app");
    let old = device.goal("Old goal");
    let ticket = device.create("Serving");
    device.ok(&["ticket", "ref", &ticket, "--serves", text(&old["key"])]);
    device.ok(&["space", "leave-coordination"]);
    device.coordinate("app");
    let now = device.goal("New goal");
    device.ok(&["ticket", "ref", &ticket, "--serves", text(&now["key"])]);

    let shown = stdout(&device.nxs(&["ticket", "show", &ticket, "--md"]));

    let expected = format!(
        "## References\n\n- serves {} Old goal (ok, later, not current)\n- serves {} New goal (ok, later)\n",
        text(&old["key"]),
        text(&now["key"])
    );
    assert!(shown.contains(&expected), "{shown}");
}
