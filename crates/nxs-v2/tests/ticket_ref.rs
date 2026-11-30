//! `nxs ticket ref` (RFC 0002, "References out of the space", "Commands, JSON and the seam"):
//! adds a `cites` reference from a ticket to a ticket of another repository space, named as
//! `<space id>/<object id>` or by a key of another space the member holds, or removes it with
//! `--remove`, through `Engine::ticket_ref`, and prints the ticket as `nxs ticket show` prints it.
//! Each reference resolves per reader: `ok` for a member that holds the target's space,
//! `not_accessible`, with its label, for one that does not. `--serves` is refused until goals are
//! targets. A refusal is v1's error object and writes nothing.
//!
//! No relay syncs two databases in a test (NEX-228), so the member of both spaces and the member
//! of one are two devices: one that initialised both repositories, and one that holds only its
//! own.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_seam::{Engine, NewReference};
use serde_json::{json, Value};

/// A device with a repository in `repo/`, its data directory in `data/`.
struct Device {
    base: PathBuf,
}

impl Device {
    fn new(test: &str) -> Device {
        let device = Device {
            base: scratch(test),
        };
        device.init("repo");
        device
    }

    /// Gives the folder `name` a repository space of this device; returns the space id.
    fn init(&self, name: &str) -> String {
        fs::create_dir_all(self.base.join(name)).unwrap();
        let out = self.nxs_in(name, &["init"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)["space"].as_str().unwrap().to_owned()
    }

    fn nxs_in(&self, name: &str, args: &[&str]) -> nxs_v2::Outcome {
        nxs(&self.base, &self.base.join(name), args)
    }

    fn nxs(&self, args: &[&str]) -> nxs_v2::Outcome {
        self.nxs_in("repo", args)
    }

    fn engine(&self) -> Engine {
        let setup = options(&self.base.join("data"));
        block_on(Engine::open_with(&self.base.join("repo"), setup)).unwrap()
    }

    /// Creates a feature titled `title` in the repository in `name`; returns it as printed.
    fn create_in(&self, name: &str, title: &str) -> Value {
        let out = self.nxs_in(
            name,
            &[
                "ticket",
                "create",
                "--type",
                "feature",
                "--title",
                title,
                "--description",
                "Why it exists",
            ],
        );
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)
    }

    fn create(&self, title: &str) -> String {
        key(&self.create_in("repo", title))
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn key(ticket: &Value) -> String {
    ticket["key"].as_str().unwrap().to_owned()
}

fn space(repo: &Path) -> String {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text
        .lines()
        .find(|l| l.trim_start().starts_with("repository"))
        .unwrap();
    line.split('"').nth(1).unwrap().to_owned()
}

fn error(out: &nxs_v2::Outcome) -> (String, String) {
    let printed = json(out);
    (
        printed["error"]["kind"].as_str().unwrap().to_owned(),
        printed["error"]["msg"].as_str().unwrap().to_owned(),
    )
}

#[test]
fn a_cite_resolves_ok_for_a_member_of_both_spaces_and_prints_the_ticket_as_show() {
    let device = Device::new("ticket-ref-ok");
    let second = device.init("second");
    let target = device.create_in("second", "Elsewhere");
    let citing = device.create("Citing");

    let out = device.nxs(&["ticket", "ref", &citing, "--cites", &key(&target)]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let printed = json(&out);
    assert_eq!(printed, json(&device.nxs(&["ticket", "show", &citing])));
    assert_eq!(
        printed["references"],
        json!([{
            "kind": "cites",
            "space": second,
            "id": target["id"],
            "label": format!("{} Elsewhere", key(&target)),
            "state": "ok",
        }])
    );
}

#[test]
fn a_cite_is_not_accessible_for_a_member_of_one_space_and_shows_its_label() {
    let device = Device::new("ticket-ref-not-accessible");
    let other = Device::new("ticket-ref-not-accessible-other");
    let target = other.create_in("repo", "Far away");
    let named = format!(
        "{}/{}",
        space(&other.base.join("repo")),
        target["id"].as_str().unwrap()
    );
    let citing = device.create("Citing");

    let out = device.nxs(&[
        "ticket", "ref", &citing, "--cites", &named, "--label", "far ka.1",
    ]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let reference = &json(&out)["references"][0];
    assert_eq!(reference["state"], "not_accessible");
    assert_eq!(reference["label"], "far ka.1");
    let text = stdout(&device.nxs(&["ticket", "show", &citing, "--md"]));
    assert!(
        text.contains("## References\n\n- cites far ka.1 (not_accessible)\n"),
        "{text}"
    );
}

#[test]
fn remove_deletes_the_reference() {
    let device = Device::new("ticket-ref-remove");
    device.init("second");
    let target = key(&device.create_in("second", "Elsewhere"));
    let citing = device.create("Citing");
    device.nxs(&["ticket", "ref", &citing, "--cites", &target]);

    let out = device.nxs(&["ticket", "ref", &citing, "--cites", &target, "--remove"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(json(&out)["references"], json!([]));
    let again = device.nxs(&["ticket", "ref", &citing, "--cites", &target, "--remove"]);
    assert_eq!(again.code, 1);
    assert_eq!(error(&again).0, "not_found");
}

#[test]
fn serves_is_refused_with_a_clear_error_until_goals_are_targets() {
    let device = Device::new("ticket-ref-serves");
    let citing = device.create("Serving");

    let out = device.nxs(&["ticket", "ref", &citing, "--serves", "cb.3"]);

    assert_eq!(out.code, 1);
    let (kind, msg) = error(&out);
    assert_eq!(kind, "validation");
    assert!(msg.contains("--serves"), "{msg}");
    assert_eq!(
        json(&device.nxs(&["ticket", "show", &citing]))["references"],
        json!([])
    );
}

#[test]
fn a_refusal_names_its_problem_with_a_code() {
    let device = Device::new("ticket-ref-refusals");
    device.init("second");
    let citing = device.create("Citing");
    let neighbour = device.create_in("repo", "Neighbour");
    let own = format!(
        "{}/{}",
        space(&device.base.join("repo")),
        neighbour["id"].as_str().unwrap()
    );

    let unknown = device.nxs(&["ticket", "ref", &citing, "--cites", "qq.9"]);
    let mine = device.nxs(&["ticket", "ref", &citing, "--cites", &own]);
    let neither = device.nxs(&["ticket", "ref", &citing, "qq.9"]);

    assert_eq!(error(&unknown).0, "key_not_found");
    assert_eq!(error(&mine).0, "validation");
    assert!(
        error(&mine).1.contains("--add-mention"),
        "{}",
        error(&mine).1
    );
    assert_eq!(error(&neither).0, "validation");
}

#[test]
fn the_engine_adds_a_reference_as_the_command_does() {
    let device = Device::new("ticket-ref-engine");
    let second = device.init("second");
    let target = device.create_in("second", "Elsewhere");
    let citing = device.create("Citing");
    let engine = device.engine();
    let reference = NewReference {
        kind: "cites".to_owned(),
        target: format!("{second}/{}", target["id"].as_str().unwrap()),
        ..NewReference::default()
    };

    let ticket = block_on(engine.ticket_ref(&citing, reference)).unwrap();

    assert_eq!(ticket.references.len(), 1);
    assert_eq!(ticket.references[0].state, "ok");
}
