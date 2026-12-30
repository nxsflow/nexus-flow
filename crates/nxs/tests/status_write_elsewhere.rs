//! NXS-373: `nxs status write` takes an `elsewhere` line target by key (RFC 0007, "Writing a
//! note"): a `remote_ticket`, `goal` or `request` given by a key alone, without its space and
//! object id, is resolved against every space the writing member holds other than the
//! repository space. One hit is written as that space's `{space, id, label}`, labelled with the
//! key and the title; two hits refuse with `ambiguous_key`, and none with `not_found`. A refusal
//! writes nothing.
//!
//! The writer is one device that initialised every repository, so it holds every space.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, nxs, options, scratch, stderr, stdout};
use nexus_flow_facade::{
    ElsewhereKind, Engine, ItemKind, NewItem, NewStatusNote, NewTarget, NoteTarget,
};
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

    fn nxs_in(&self, name: &str, args: &[&str]) -> nxs::Outcome {
        nxs(&self.base, &self.base.join(name), args)
    }

    /// Runs `args` in `repo/`, which must succeed; returns what it printed.
    fn ok(&self, args: &[&str]) -> Value {
        let out = self.nxs_in("repo", args);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)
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

    /// `nxs status write -` in `repo/`, with a note whose one line points at `target`, or at
    /// nothing for `null`.
    fn write(&self, target: Value) -> nxs::Outcome {
        let data = self.base.join("data");
        let text = note(target).to_string();
        nxs::run_with_stdin(
            ["nxs", "status", "write", "-"],
            &self.base.join("repo"),
            || Ok(options(&data)),
            &mut text.as_bytes(),
        )
    }

    fn engine(&self) -> Engine {
        let setup = options(&self.base.join("data"));
        block_on(Engine::open_with(&self.base.join("repo"), setup)).unwrap()
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// A note of 2026-12-08 with one `changed` line that points at `target`.
fn note(target: Value) -> Value {
    json!({
        "date": "2026-12-08",
        "time_zone": "Europe/Berlin",
        "since": "2026-12-07T05:00:00Z",
        "until": "2026-12-08T05:00:00Z",
        "headline": "Elsewhere",
        "body": "",
        "items": [{ "kind": "changed", "text": "Shipped there", "target": target }]
    })
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

fn kind(out: &nxs::Outcome) -> String {
    text(&json(out)["error"]["kind"]).to_owned()
}

#[test]
fn a_key_one_held_space_resolves_is_written_as_that_spaces_target() {
    let device = Device::new("status-write-elsewhere-one");
    let second = device.init("second");
    let ticket = device.create_in("second", "Shipped there");
    let key = text(&ticket["key"]);

    let out = device.write(json!({ "kind": "remote_ticket", "label": key }));

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(
        json(&out)["items"][0]["target"],
        json!({
            "kind": "remote_ticket", "id": ticket["id"], "label": format!("{key} Shipped there"),
            "space": second, "status": "open", "done": false, "on_main": null, "state": "ok"
        }),
        "read now from the copy of the other space, as show reads it"
    );
}

#[test]
fn a_goal_is_resolved_by_its_key_in_the_coordination_space() {
    let device = Device::new("status-write-elsewhere-goal");
    let created = device.ok(&["space", "create-coordination", "--name", "group"]);
    let coordination = text(&created["coordination"]).to_owned();
    let goal = device.ok(&[
        "goal",
        "add",
        "--coordination",
        "--consumer",
        "group",
        "--title",
        "Ship it",
    ]);
    let key = text(&goal["key"]);

    let out = device.write(json!({ "kind": "goal", "id": key }));

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let target = &json(&out)["items"][0]["target"];
    assert_eq!(target["space"], json!(coordination));
    assert_eq!(target["id"], goal["id"]);
    assert_eq!(target["label"], json!(format!("{key} Ship it")));
}

#[test]
fn a_key_two_held_spaces_resolve_is_ambiguous_key() {
    let device = Device::new("status-write-elsewhere-two");
    device.init("second");
    device.init("third");
    let there = device.create_in("second", "There");
    let also = device.create_in("third", "Also there");
    assert_eq!(
        there["key"], also["key"],
        "one tag numbers each space alike"
    );

    let out = device.write(json!({ "kind": "remote_ticket", "label": there["key"] }));

    assert_eq!(out.code, 1, "{}", stdout(&out));
    assert_eq!(kind(&out), "ambiguous_key");
    let msg = text(&json(&out)["error"]["msg"]).to_owned();
    for ticket in [&there, &also] {
        assert!(msg.contains(text(&ticket["id"])), "{msg}");
    }
    let after = device.write(Value::Null);
    assert_eq!(after.code, 0, "{}", stdout(&after));
    assert_eq!(stderr(&after), "", "the refused note was not written");
}

#[test]
fn a_key_no_held_space_resolves_is_not_found() {
    let device = Device::new("status-write-elsewhere-none");
    device.init("second");
    let own = device.create_in("repo", "Here");

    let unknown = device.write(json!({ "kind": "remote_ticket", "label": "qq.9" }));
    let own = device.write(json!({ "kind": "remote_ticket", "label": own["key"] }));
    let goal = device.write(json!({ "kind": "goal", "label": "qq.9" }));

    for out in [unknown, own, goal] {
        assert_eq!(out.code, 1, "{}", stdout(&out));
        assert_eq!(kind(&out), "not_found", "{}", stdout(&out));
    }
}

#[test]
fn the_engine_resolves_a_key_as_the_command_does() {
    let device = Device::new("status-write-elsewhere-engine");
    let second = device.init("second");
    let ticket = device.create_in("second", "Shipped there");

    let written = block_on(device.engine().status_write(NewStatusNote {
        date: "2026-12-08".to_owned(),
        time_zone: "Europe/Berlin".to_owned(),
        since: "2026-12-07T05:00:00Z".to_owned(),
        until: "2026-12-08T05:00:00Z".to_owned(),
        headline: "Elsewhere".to_owned(),
        items: vec![NewItem {
            kind: ItemKind::Changed,
            text: "Shipped there".to_owned(),
            target: Some(NewTarget::ElsewhereKey {
                kind: ElsewhereKind::RemoteTicket,
                key: text(&ticket["key"]).to_owned(),
            }),
        }],
        ..NewStatusNote::default()
    }))
    .unwrap();

    let Some(NoteTarget::Elsewhere { space, id, .. }) = &written.note.items[0].target else {
        panic!("{:?}", written.note.items);
    };
    assert_eq!(
        (space.as_str(), id.as_str()),
        (second.as_str(), text(&ticket["id"]))
    );
}
