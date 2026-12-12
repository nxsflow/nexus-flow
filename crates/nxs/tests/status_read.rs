//! `nxs status list`, `show` and `waiting` (RFC 0007, "Reading notes", "Derived state"): each
//! verb prints what its `Engine` counterpart returns, JSON by default and Markdown with `--md`.
//! A corrected note is hidden unless `--all`, and `show` lists it under `corrected`; a `waits`
//! line on a ticket closed since reads `open: false`, and `(answered)` in Markdown; two
//! uncorrected notes of a day make `show <date>` fail with `ambiguous_note`. The same local copy
//! prints the same bytes.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_facade::{Engine, NoteKey, StatusFilter};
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

    /// Runs `args`, which must succeed; returns what it printed as JSON.
    fn ok(&self, args: &[&str]) -> Value {
        let out = self.nxs(args);
        assert_eq!(out.code, 0, "{args:?}: {}", stdout(&out));
        json(&out)
    }

    fn ticket(&self, kind: &str, title: &str) -> String {
        let created = self.ok(&[
            "ticket",
            "create",
            "--type",
            kind,
            "--title",
            title,
            "--description",
            "Why",
        ]);
        created["key"].as_str().unwrap().to_owned()
    }

    /// Writes `note` with `nxs status write`; returns its id.
    fn write(&self, note: Value) -> String {
        fs::write(self.dir().join("note.json"), note.to_string()).unwrap();
        self.ok(&["status", "write", "note.json"])["id"]
            .as_str()
            .unwrap()
            .to_owned()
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

fn note(date: &str, hour: u32, headline: &str, items: Value) -> Value {
    json!({
        "date": date,
        "time_zone": "Europe/Berlin",
        "since": format!("{date}T00:00:00Z"),
        "until": format!("{date}T{hour:02}:00:00Z"),
        "headline": headline,
        "body": "As the template asks.",
        "items": items,
    })
}

fn ids(printed: &Value) -> Vec<&str> {
    printed["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap())
        .collect()
}

/// A repository with a corrected note, its correction, and a waits line on a question and on a
/// ticket closed since: what every test below reads.
fn day(repo: &Repo) -> (String, String, String) {
    let asked = repo.ticket("question", "Which handle?");
    let fixed = repo.ticket("feature", "Fix the relay");
    repo.ok(&[
        "ticket",
        "work",
        &fixed,
        "--artifact",
        "https://example.com/relay-fix",
    ]);
    let first = repo.write(note("2026-12-08", 5, "First", json!([])));
    let mut fix = note(
        "2026-12-08",
        6,
        "Fixed",
        json!([
            { "kind": "waits", "text": "The relay fix", "target": { "kind": "ticket", "label": fixed } },
            { "kind": "waits", "text": "The handle", "target": { "kind": "ticket", "label": asked } },
            { "kind": "changed", "text": "CI was red" }
        ]),
    );
    fix["corrects"] = json!(first);
    let fix = repo.write(fix);
    repo.write(note("2026-12-07", 5, "The day before", json!([])));
    repo.ok(&["ticket", "close", &fixed, "--reason", "Fixed"]);
    (first, fix, asked)
}

#[test]
fn a_corrected_note_is_hidden_unless_all_and_show_lists_it_under_corrected() {
    let repo = Repo::new("status-read-corrected");
    let (first, fix, _) = day(&repo);

    let listed = repo.ok(&["status", "list"]);
    assert_eq!(ids(&listed).len(), 2);
    assert_eq!(ids(&listed)[0], fix);
    assert!(!ids(&listed).contains(&first.as_str()));
    let all = repo.ok(&["status", "list", "--all"]);
    assert_eq!(&ids(&all)[..2], [fix.as_str(), first.as_str()]);

    let shown = repo.ok(&["status", "show"]);
    assert_eq!(shown["id"], json!(fix));
    assert_eq!(
        shown["corrects"],
        json!({ "id": first, "headline": "First" })
    );
    assert_eq!(
        shown["corrected"],
        json!([{ "id": first, "headline": "First" }])
    );
    assert_eq!(shown["edited"], Value::Null, "no space.inspect in 0.1");
    assert_eq!(shown["deleted"], json!(false));
    let older = repo.ok(&["status", "show", &first]);
    assert_eq!(
        older["corrected_by"],
        json!({ "id": fix, "headline": "Fixed" })
    );
}

#[test]
fn a_waits_line_on_a_ticket_closed_since_is_answered() {
    let repo = Repo::new("status-read-answered");
    let (_, _, asked) = day(&repo);

    let shown = repo.ok(&["status", "show", "2026-12-08"]);
    let waits: Vec<(&str, &Value)> = shown["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == json!("waits"))
        .map(|i| (i["text"].as_str().unwrap(), &i["open"]))
        .collect();
    assert_eq!(
        waits,
        [
            ("The relay fix", &json!(false)),
            ("The handle", &json!(true))
        ]
    );
    let relay = shown["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["text"] == json!("The relay fix"))
        .unwrap();
    assert_eq!(relay["target"]["status"], json!("closed"), "read now");
    let md = stdout(&repo.nxs(&["status", "show", "2026-12-08", "--md"]));
    assert!(
        md.contains("\n## What waits for the owner\n\n- The relay fix (")
            && md.contains(") (answered)\n- The handle ("),
        "{md}"
    );
    assert!(
        !md.contains(&format!("The handle ({asked}) (answered)")),
        "{md}"
    );

    let waiting = repo.ok(&["status", "waiting"]);
    let entries = waiting["waiting"].as_array().unwrap();
    assert_eq!(entries.len(), 1, "{waiting}");
    assert_eq!(entries[0]["text"], json!("The handle"));
    assert_eq!(entries[0]["note"]["id"], shown["id"]);
    assert_eq!(entries[0]["note"]["date"], json!("2026-12-08"));
    assert_eq!(entries[0]["space"], shown["space"]);
    assert_eq!(entries[0]["open"], json!(true));
}

#[test]
fn two_uncorrected_notes_of_a_day_make_show_ambiguous() {
    let repo = Repo::new("status-read-ambiguous");
    let one = repo.write(note("2026-12-08", 5, "One", json!([])));
    let two = repo.write(note("2026-12-08", 6, "Two", json!([])));

    let out = repo.nxs(&["status", "show", "2026-12-08"]);

    assert_eq!(out.code, 1, "{}", stdout(&out));
    let error = &json(&out)["error"];
    assert_eq!(error["kind"], json!("ambiguous_note"));
    let msg = error["msg"].as_str().unwrap_or_default();
    assert!(msg.contains(&one) && msg.contains(&two), "{error}");
    assert_eq!(repo.ok(&["status", "show", &one])["id"], json!(one));
    let missing = repo.nxs(&["status", "show", "2026-12-01"]);
    assert_eq!(json(&missing)["error"]["kind"], json!("not_found"));
}

#[test]
fn every_verb_prints_what_its_engine_counterpart_returns() {
    let repo = Repo::new("status-read-parity");
    let (first, fix, _) = day(&repo);
    let engine = repo.engine();

    for (args, filter) in [
        (vec![], StatusFilter::default()),
        (
            vec!["--all"],
            StatusFilter {
                all: true,
                ..StatusFilter::default()
            },
        ),
        (
            vec!["--since", "2026-12-08", "--limit", "1"],
            StatusFilter {
                since: Some("2026-12-08".to_owned()),
                limit: Some(1),
                ..StatusFilter::default()
            },
        ),
        (
            vec!["--until", "2026-12-07", "--all-spaces"],
            StatusFilter {
                until: Some("2026-12-07".to_owned()),
                all_spaces: true,
                ..StatusFilter::default()
            },
        ),
    ] {
        let mut argv = vec!["status", "list"];
        argv.extend_from_slice(&args);
        let printed = repo.ok(&argv);
        let notes = block_on(engine.status_notes(&filter)).unwrap();
        let expected: Vec<&str> = notes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids(&printed), expected, "{args:?}");
        for (printed, note) in printed["notes"].as_array().unwrap().iter().zip(&notes) {
            let opens: Vec<Value> = note.items.iter().map(|i| json!(i.open)).collect();
            let printed_opens: Vec<Value> = printed["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| i["open"].clone())
                .collect();
            assert_eq!(printed_opens, opens, "{args:?}");
            assert_eq!(printed["headline"], json!(note.headline));
            assert_eq!(
                printed["corrects"]["id"],
                json!(note.corrects.as_ref().map(|c| &c.id))
            );
        }
        argv.push("--index");
        let index = repo.ok(&argv);
        let rows = index["notes"].as_array().unwrap();
        assert_eq!(rows.len(), notes.len(), "{args:?}");
        for (row, note) in rows.iter().zip(&notes) {
            let waiting = note.items.iter().filter(|i| i.open == Some(true)).count();
            let mut keys: Vec<&str> = row
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            keys.sort_unstable();
            assert_eq!(
                keys,
                [
                    "corrected_by",
                    "date",
                    "headline",
                    "health",
                    "health_computed",
                    "id",
                    "repository",
                    "space",
                    "waiting"
                ],
                "the fields of --index, sorted"
            );
            assert_eq!(row["id"], json!(note.id));
            assert_eq!(row["waiting"], json!(waiting), "{args:?}");
        }
    }

    for (args, key) in [
        (vec![], NoteKey::Newest),
        (vec!["2026-12-07"], NoteKey::Date("2026-12-07".to_owned())),
        (vec![first.as_str()], NoteKey::Id(first.clone())),
    ] {
        let mut argv = vec!["status", "show"];
        argv.extend_from_slice(&args);
        let printed = repo.ok(&argv);
        let note = block_on(engine.status_note(&key)).unwrap();
        assert_eq!(printed["id"], json!(note.id), "{args:?}");
        assert_eq!(
            printed["corrected_by"]["id"],
            json!(note.corrected_by.as_ref().map(|c| &c.id))
        );
        let corrected: Vec<&str> = note.corrected.iter().map(|c| c.id.as_str()).collect();
        let printed_corrected: Vec<&str> = printed["corrected"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["id"].as_str().unwrap())
            .collect();
        assert_eq!(printed_corrected, corrected, "{args:?}");
    }

    for (args, all_spaces) in [(vec![], false), (vec!["--all-spaces"], true)] {
        let mut argv = vec!["status", "waiting"];
        argv.extend_from_slice(&args);
        let printed = repo.ok(&argv);
        let waiting = block_on(engine.status_waiting(all_spaces)).unwrap();
        let expected: Vec<Value> = waiting
            .iter()
            .map(|w| json!([w.space, w.note.as_ref().map(|n| &n.id), w.item.text]))
            .collect();
        let entries: Vec<Value> = printed["waiting"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| json!([e["space"], e["note"]["id"], e["text"]]))
            .collect();
        assert_eq!(entries, expected, "{args:?}");
    }
    assert_eq!(fix.len(), 32);
}

#[test]
fn the_same_copy_prints_the_same_bytes() {
    let repo = Repo::new("status-read-bytes");
    let (first, _, _) = day(&repo);

    for args in [
        vec!["status", "list"],
        vec!["status", "list", "--all", "--md"],
        vec!["status", "list", "--index"],
        vec!["status", "list", "--index", "--md"],
        vec!["status", "show"],
        vec!["status", "show", "--md"],
        vec!["status", "show", first.as_str(), "--md"],
        vec!["status", "waiting"],
        vec!["status", "waiting", "--md"],
    ] {
        let once = repo.nxs(&args);
        let twice = repo.nxs(&args);
        assert_eq!(once.code, 0, "{args:?}: {}", stdout(&once));
        assert_eq!(stdout(&once), stdout(&twice), "{args:?}");
    }
    assert_eq!(
        stdout(&repo.nxs(&["status", "list", "--index", "--md"])),
        "2026-12-08 · - · none · Fixed · 1 waiting\n2026-12-07 · - · none · The day before · 0 waiting\n"
    );
    let shown = stdout(&repo.nxs(&["status", "show", "--md"]));
    assert!(
        shown.starts_with("# - · 2026-12-08\n\nHealth: no_coordination_space\n\nFixed\n"),
        "{shown}"
    );
    let waiting = stdout(&repo.nxs(&["status", "waiting", "--md"]));
    assert!(waiting.starts_with("- The handle ("), "{waiting}");
    assert!(waiting.ends_with(") · 2026-12-08\n"), "{waiting}");
}
