//! `nxs status write <file | ->` (RFC 0007, "Writing a note"): reads a note in the draft's shape
//! from a file or stdin, writes it through `Engine::status_write`, and prints the note as stored
//! in the shape of "Reading notes". `repository`, `author`, `health_computed` and `goals` in the
//! input are ignored, so what is stored is the store's. A second note of a day is written with a
//! warning on stderr. A refusal prints its code as the error's kind.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, nxs, options, scratch, stderr, stdout};
use nexus_flow_facade::{Engine, ItemKind, NewItem, NewStatusNote, NewTarget, NoteTarget};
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

    fn dir(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn nxs(&self, args: &[&str]) -> nxs::Outcome {
        nxs(&self.base, &self.dir(), args)
    }

    /// `nxs status write -` with `input` on stdin.
    fn write_stdin(&self, input: &Value) -> nxs::Outcome {
        let data = self.base.join("data");
        let text = input.to_string();
        nxs::run_with_stdin(
            ["nxs", "status", "write", "-"],
            &self.dir(),
            || Ok(options(&data)),
            &mut text.as_bytes(),
        )
    }

    fn engine(&self) -> Engine {
        let setup = options(&self.base.join("data"));
        block_on(Engine::open_with(&self.dir(), setup)).unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// A draft as `nxs status draft` prints it, with a headline, a body, a line and what the writer
/// cannot give.
fn input(repo: &Repo, key: &str) -> Value {
    let out = repo.nxs(&[
        "status",
        "draft",
        "--since",
        "2026-12-07T05:00:00Z",
        "--now",
        "2026-12-08T05:00:00Z",
        "--time-zone",
        "Europe/Berlin",
    ]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    let mut draft = json(&out);
    draft["headline"] = json!("The write is in");
    draft["body"] = json!("As the template asks.");
    draft["items"] = json!([
        {
            "kind": "changed", "position": 1, "text": "Opened",
            "target": { "kind": "ticket", "id": null, "label": key }
        },
        {
            "kind": "waits", "position": 1, "text": "Review",
            "target": { "kind": "pr", "url": "https://github.com/o/r/pull/9" }
        }
    ]);
    draft["repository"] = json!("forged");
    draft["author"] = json!("forged");
    draft["health_computed"] = json!("on_track");
    draft["goals"] = json!([{ "goal": { "id": "x", "space": "y", "label": "Forged" } }]);
    draft
}

#[test]
fn a_note_from_a_file_is_written_and_printed_as_the_engine_returns_it() {
    let repo = Repo::new("status-write-file");
    let key = json(&repo.nxs(&[
        "ticket",
        "create",
        "--type",
        "feature",
        "--title",
        "Opened",
        "--description",
        "Why",
    ]))["key"]
        .as_str()
        .unwrap()
        .to_owned();
    fs::write(repo.dir().join("note.json"), input(&repo, &key).to_string()).unwrap();

    let out = repo.nxs(&["status", "write", "note.json"]);

    assert_eq!(out.code, 0, "{}{}", stdout(&out), stderr(&out));
    assert_eq!(stderr(&out), "", "the first note of its day");
    let printed = json(&out);
    assert_eq!(
        printed["repository"],
        Value::Null,
        "the store's, not the input's"
    );
    assert_ne!(printed["author"], json!("forged"));
    assert_eq!(printed["health_computed"], Value::Null);
    assert_eq!(printed["health_basis"], json!("no_coordination_space"));
    assert_eq!(printed["goals"], json!([]));
    assert_eq!(printed["corrects"], Value::Null);
    assert_eq!(printed["corrected_by"], Value::Null);
    assert_eq!(printed["corrected"], json!([]));
    assert_eq!(
        printed["edited"],
        Value::Null,
        "no space.inspect in 0.1 (NEX-209)"
    );
    assert_eq!(printed["deleted"], json!(false));
    let engine = block_on(repo.engine().status_write(NewStatusNote {
        date: "2026-12-08".to_owned(),
        time_zone: "Europe/Berlin".to_owned(),
        since: "2026-12-07T05:00:00Z".to_owned(),
        until: "2026-12-08T05:00:00Z".to_owned(),
        headline: "The write is in".to_owned(),
        body: "As the template asks.".to_owned(),
        items: vec![
            NewItem {
                kind: ItemKind::Changed,
                text: "Opened".to_owned(),
                target: Some(NewTarget::Ticket(key.clone())),
            },
            NewItem {
                kind: ItemKind::Waits,
                text: "Review".to_owned(),
                target: Some(NewTarget::Pr("https://github.com/o/r/pull/9".to_owned())),
            },
        ],
        ..NewStatusNote::default()
    }))
    .unwrap();
    let note = engine.note;
    let Some(NoteTarget::Ticket { id: ticket_id, .. }) = &note.items[0].target else {
        panic!("{note:?}");
    };
    assert_eq!(
        engine.same_day,
        [printed["id"].as_str().unwrap().to_owned()]
    );
    assert_eq!(printed["space"], json!(note.space));
    assert_eq!(printed["author"], json!(note.author));
    assert_eq!(printed["date"], json!(note.date));
    assert_eq!(printed["since"], json!(note.since));
    assert_eq!(printed["until"], json!(note.until));
    assert_eq!(printed["headline"], json!(note.headline));
    assert_eq!(
        printed["items"],
        json!([
            {
                "kind": "changed", "position": 1, "text": "Opened",
                "target": {
                    "kind": "ticket", "id": ticket_id,
                    "label": key, "space": null, "status": "open", "done": false,
                    "on_main": false, "state": "ok"
                },
                "open": null
            },
            {
                "kind": "waits", "position": 1, "text": "Review",
                "target": {
                    "kind": "pr", "id": null, "label": "#9", "url": "https://github.com/o/r/pull/9",
                    "space": null, "status": null, "done": null, "on_main": null, "state": null
                },
                "open": null
            }
        ])
    );
}

#[test]
fn a_second_note_of_a_day_warns_and_is_written() {
    let repo = Repo::new("status-write-second");
    let key = json(&repo.nxs(&[
        "ticket",
        "create",
        "--type",
        "feature",
        "--title",
        "Opened",
        "--description",
        "Why",
    ]))["key"]
        .as_str()
        .unwrap()
        .to_owned();
    let note = input(&repo, &key);
    let first = repo.write_stdin(&note);
    assert_eq!(first.code, 0, "{}", stdout(&first));
    let first_id = json(&first)["id"].as_str().unwrap().to_owned();

    let second = repo.write_stdin(&note);

    assert_eq!(second.code, 0, "{}", stdout(&second));
    assert_ne!(json(&second)["id"].as_str().unwrap(), first_id);
    let warning = stderr(&second);
    assert!(
        warning.starts_with("warning: ") && warning.contains(&first_id),
        "{warning}"
    );
}

#[test]
fn a_refused_note_prints_its_code() {
    let repo = Repo::new("status-write-refused");
    let key = json(&repo.nxs(&[
        "ticket",
        "create",
        "--type",
        "feature",
        "--title",
        "Opened",
        "--description",
        "Why",
    ]))["key"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut secret = input(&repo, &key);
    secret["body"] = json!(format!("token ghp_{}", "b".repeat(36)));
    let mut override_ = input(&repo, &key);
    override_["health"] = json!("off_track");
    let mut kind = input(&repo, &key);
    kind["items"][0]["kind"] = json!("shipped");

    for (note, code) in [
        (secret, "secret_in_note"),
        (override_, "health_override_needs_reason"),
        (kind, "validation"),
    ] {
        let out = repo.write_stdin(&note);
        assert_eq!(out.code, 1, "{}", stdout(&out));
        assert_eq!(json(&out)["error"]["kind"], json!(code), "{}", stdout(&out));
    }
}
