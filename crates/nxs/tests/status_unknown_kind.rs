//! A line of a kind this version does not know, as a later version writes one (RFC 0007,
//! "`statusItem`": "an old reader shows an unknown kind as written"): `nxs status show` and
//! `list` print it after the five kinds this version knows, with `"kind": null`, since
//! NoCentralDB reads an option its lock does not declare as unset, and its position, text and
//! target as stored; with `--md` under a heading of its own. `nxs status waiting` and `list
//! --index` never count it as waiting.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{json, nxs, options, scratch, stdout};
use nexus_flow_facade::testing::status::line_of_a_later_kind;
use serde_json::{json, Value};

struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let out = nxs(&base, &base.join("repo"), &["init"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        Repo { base }
    }

    fn nxs(&self, args: &[&str]) -> nxs::Outcome {
        nxs(&self.base, &self.base.join("repo"), args)
    }

    fn ok(&self, args: &[&str]) -> Value {
        let out = self.nxs(args);
        assert_eq!(out.code, 0, "{args:?}: {}", stdout(&out));
        json(&out)
    }

    fn md(&self, args: &[&str]) -> String {
        let out = self.nxs(args);
        assert_eq!(out.code, 0, "{args:?}: {}", stdout(&out));
        stdout(&out)
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// A note with a `waits` line on an open question and a `changed` line, written by `nxs status
/// write`, and two lines of the kind `shipped` a later version wrote into it: one on a pull
/// request, one on nothing.
fn written(repo: &Repo) {
    let asked = repo.ok(&[
        "ticket",
        "create",
        "--type",
        "question",
        "--title",
        "Which handle?",
        "--description",
        "Why",
    ])["key"]
        .as_str()
        .unwrap()
        .to_owned();
    let note = json!({
        "date": "2026-12-08",
        "time_zone": "Europe/Berlin",
        "since": "2026-12-08T00:00:00Z",
        "until": "2026-12-08T05:00:00Z",
        "headline": "A later kind",
        "body": "As the template asks.",
        "items": [
            { "kind": "waits", "text": "The handle", "target": { "kind": "ticket", "label": asked } },
            { "kind": "changed", "text": "CI was red" }
        ],
    });
    let path = repo.base.join("repo").join("note.json");
    fs::write(&path, note.to_string()).unwrap();
    let written = repo.ok(&["status", "write", "note.json"]);
    let (space, id) = (
        written["space"].as_str().unwrap(),
        written["id"].as_str().unwrap(),
    );
    let setup = options(&repo.base.join("data"));
    for (position, fields) in [
        (
            2,
            vec![
                ("text", "Shipped the relay"),
                ("label", "#7"),
                ("pr", "https://github.com/o/r/pull/7"),
            ],
        ),
        (1, vec![("text", "Shipped 0.7")]),
    ] {
        common::block_on(line_of_a_later_kind(
            &setup.data,
            setup.keys.clone(),
            space,
            id,
            "shipped",
            position,
            &fields,
        ));
    }
}

/// The lines of a note as `show` and `list` print them: kind, position and text.
fn lines(note: &Value) -> Vec<(Value, Value, Value)> {
    note["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| (i["kind"].clone(), i["position"].clone(), i["text"].clone()))
        .collect()
}

#[test]
fn show_and_list_print_a_line_of_a_later_kind_after_the_known_kinds() {
    let repo = Repo::new("status-unknown-kind");
    written(&repo);

    let shown = repo.ok(&["status", "show"]);

    assert_eq!(
        lines(&shown),
        [
            (json!("changed"), json!(1), json!("CI was red")),
            (json!("waits"), json!(1), json!("The handle")),
            (Value::Null, json!(1), json!("Shipped 0.7")),
            (Value::Null, json!(2), json!("Shipped the relay")),
        ]
    );
    assert_eq!(shown["items"][2]["target"], Value::Null);
    assert_eq!(shown["items"][2]["open"], Value::Null);
    let pr = &shown["items"][3]["target"];
    assert_eq!(
        (&pr["kind"], &pr["label"], &pr["url"]),
        (
            &json!("pr"),
            &json!("#7"),
            &json!("https://github.com/o/r/pull/7")
        )
    );
    let listed = repo.ok(&["status", "list"]);
    assert_eq!(listed["notes"][0]["items"], shown["items"]);

    let md = repo.md(&["status", "show", "--md"]);
    assert!(
        md.ends_with(
            "\n## Of a kind this version does not know\n\n- Shipped 0.7\n- Shipped the relay (#7)\n"
        ),
        "{md}"
    );
    let md = repo.md(&["status", "list", "--md"]);
    assert!(
        md.contains("\n## Of a kind this version does not know\n\n- Shipped 0.7\n"),
        "{md}"
    );
}

#[test]
fn a_line_of_a_later_kind_is_never_counted_as_waiting() {
    let repo = Repo::new("status-unknown-kind-waiting");
    written(&repo);

    let waiting = repo.ok(&["status", "waiting"]);
    let texts: Vec<&Value> = waiting["waiting"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| &e["text"])
        .collect();
    assert_eq!(texts, [&json!("The handle")]);
    assert_eq!(
        repo.md(&["status", "waiting", "--md"]).lines().count(),
        1,
        "one bullet"
    );

    let index = repo.ok(&["status", "list", "--index"]);
    assert_eq!(index["notes"][0]["waiting"], json!(1));
    assert!(repo
        .md(&["status", "list", "--index", "--md"])
        .ends_with(" · 1 waiting\n"));
}
