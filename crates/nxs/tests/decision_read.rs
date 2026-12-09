//! `nxs decision list` and `nxs decision show` (RFC 0003, "Reading decisions"): the index by
//! default, every selected decision in full with `--full`, the filters `--current`, `--ticket`,
//! `--topic` and `--since`, and one decision by handle or object id. Each prints what its
//! `Engine` counterpart returns, JSON by default and Markdown with `--md`, and the same local copy
//! gives the same bytes. An ambiguous handle is refused with the object ids it names.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_facade::{DecisionFilter, DecisionKey, Engine};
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

    /// A repository whose checkout is a git repository on `main` with one commit, `Start`.
    fn with_git(test: &str) -> Repo {
        let repo = Repo::new(test);
        repo.git(&["init", "-q", "-b", "main"]);
        repo.git(&["commit", "-q", "--allow-empty", "-m", "Start"]);
        repo
    }

    fn nxs(&self, args: &[&str]) -> nxs::Outcome {
        nxs(&self.base, &self.base.join("repo"), args)
    }

    fn engine(&self) -> Engine {
        let setup = options(&self.base.join("data"));
        block_on(Engine::open_with(&self.base.join("repo"), setup)).unwrap()
    }

    /// `nxs decision add` with `args`, which must succeed; returns the decision it printed.
    fn add(&self, args: &[&str]) -> Value {
        let mut argv = vec![
            "decision",
            "add",
            "--why",
            "Decisions and status notes point at tickets all the time",
            "--instead-of",
            "A space per module per repository",
            "--decided-by",
            "Carsten",
        ];
        argv.extend_from_slice(args);
        let out = self.nxs(&argv);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)
    }

    fn git(&self, args: &[&str]) {
        git(&self.base.join("repo"), args);
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// Runs git in `dir`, without the machine's configuration; panics when git fails.
fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
}

const SPACES: &[&str] = &[
    "--title",
    "One NoCentralDB space per repository holds its tickets, decisions and status notes",
    "--topic",
    "storage",
    "--topic",
    "nocentraldb",
    "--topic",
    "spaces",
    "--ticket",
    "NEX-15",
    "--date",
    "2026-11-15",
    "--slug",
    "one-space-per-repository",
];

/// The golden file `name`, with the object id and the author each test draws anew filled in.
fn golden(name: &str, decision: &Value) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
        .replace("{id}", decision["id"].as_str().unwrap())
        .replace("{author}", decision["author"].as_str().unwrap())
}

#[test]
fn the_same_local_copy_prints_the_same_bytes_as_the_golden_files() {
    let repo = Repo::new("decision-read-golden");
    let decision = repo.add(SPACES);
    let handle = "2026-11-15-NEX-15-one-space-per-repository";

    for (args, name) in [
        (vec!["decision", "list"], "decision-list.json"),
        (
            vec!["decision", "list", "--full"],
            "decision-list-full.json",
        ),
        (vec!["decision", "show", handle], "decision-show.json"),
        (vec!["decision", "list", "--md"], "decision-list.md"),
        (vec!["--md", "decision", "show", handle], "decision-show.md"),
    ] {
        let first = repo.nxs(&args);
        let second = repo.nxs(&args);
        assert_eq!(first.code, 0, "{args:?}: {}", stdout(&first));
        assert_eq!(stdout(&first), golden(name, &decision), "{args:?}");
        assert_eq!(second.stdout, first.stdout, "{args:?}: the same bytes");
    }
}

#[test]
fn an_index_line_holds_the_first_eight_fields_of_the_decision_in_full() {
    let repo = Repo::new("decision-read-keys");
    repo.add(SPACES);

    let line = &json(&repo.nxs(&["decision", "list"]))["decisions"][0];
    let full = &json(&repo.nxs(&["decision", "list", "--full"]))["decisions"][0];

    let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    let mut expected = vec![
        "id",
        "handle",
        "date",
        "tickets",
        "title",
        "in_force",
        "on_main",
        "superseded_by",
    ];
    expected.sort();
    assert_eq!(keys(line), expected);
    for key in &expected {
        assert_eq!(line[key], full[key], "{key}");
    }
    let mut full_keys = vec![
        "id",
        "handle",
        "date",
        "tickets",
        "subjects",
        "title",
        "decided_by",
        "why",
        "instead_of",
        "topics",
        "body",
        "supersedes",
        "superseded_by",
        "in_force",
        "pr",
        "on_main",
        "author",
        "edited",
        "deleted",
    ];
    full_keys.sort();
    assert_eq!(keys(full), full_keys);
}

#[test]
fn a_markdown_index_line_names_its_state_and_ends_with_its_handle() {
    let repo = Repo::with_git("decision-read-md-line");
    let old = repo.add(&[
        "--title",
        "The old rule",
        "--topic",
        "store",
        "--ticket",
        "NEX-1",
        "--date",
        "2026-11-20",
    ]);
    let old_handle = old["handle"].as_str().unwrap();
    let newer = repo.add(&[
        "--title",
        "The new rule",
        "--topic",
        "store",
        "--ticket",
        "NEX-2",
        "--date",
        "2026-11-24",
        "--supersedes",
        old_handle,
        "--pr",
        "https://github.com/nxsflow/nexus-flow/pull/77",
    ]);
    let newer_handle = newer["handle"].as_str().unwrap();

    let out = repo.nxs(&["decision", "list", "--md"]);

    assert_eq!(
        stdout(&out),
        format!(
            "2026-11-20 · NEX-1 · The old rule · superseded by {newer_handle} · {old_handle}\n\
             2026-11-24 · NEX-2 · The new rule · not yet on main · {newer_handle}\n"
        )
    );
    let current = repo.nxs(&["decision", "list", "--current", "--md"]);
    assert_eq!(
        stdout(&current),
        format!("2026-11-24 · NEX-2 · The new rule · not yet on main · {newer_handle}\n")
    );
    let full = repo.nxs(&["decision", "show", old_handle, "--md"]);
    assert!(
        stdout(&full).ends_with(&format!("\n> Superseded by {newer_handle}\n")),
        "{}",
        stdout(&full)
    );
    let full = stdout(&repo.nxs(&["decision", "list", "--full", "--md"]));
    assert!(
        full.contains("\n\n# 2026-11-24 · NEX-2 · The new rule\n"),
        "decisions in full are separated by a blank line: {full}"
    );
    assert!(
        full.ends_with("\n> Not yet on main (https://github.com/nxsflow/nexus-flow/pull/77)\n"),
        "{full}"
    );
}

#[test]
fn an_ambiguous_handle_is_refused_with_its_object_ids_and_its_lines_end_with_them() {
    let repo = Repo::new("decision-read-ambiguous");
    let first = repo.add(SPACES);
    let second = repo.add(SPACES);
    let handle = first["handle"].as_str().unwrap();
    let (a, b) = (
        first["id"].as_str().unwrap(),
        second["id"].as_str().unwrap(),
    );

    let out = repo.nxs(&["decision", "show", handle]);

    assert_eq!(out.code, 1);
    let error = &json(&out)["error"];
    assert_eq!(error["kind"], "validation");
    let msg = error["msg"].as_str().unwrap();
    assert!(
        msg.contains(handle) && msg.contains(a) && msg.contains(b),
        "{msg}"
    );
    let by_id = json(&repo.nxs(&["decision", "show", b]));
    assert_eq!(by_id["id"], second["id"]);

    let lines = stdout(&repo.nxs(&["decision", "list", "--md"]));
    let ends: Vec<&str> = lines
        .lines()
        .map(|l| l.rsplit(" · ").next().unwrap())
        .collect();
    let mut ids = vec![a, b];
    ids.sort();
    let mut ends_sorted = ends.clone();
    ends_sorted.sort();
    assert_eq!(ends_sorted, ids, "each line ends with a key show accepts");
}

#[test]
fn an_empty_list_prints_a_line_in_markdown_and_an_empty_array_in_json() {
    let repo = Repo::new("decision-read-empty");
    let none = json!({"id": "", "author": ""});

    for args in [
        vec!["decision", "list", "--md"],
        vec!["decision", "list", "--full", "--md"],
    ] {
        let out = repo.nxs(&args);
        assert_eq!(out.code, 0, "{args:?}: {}", stdout(&out));
        assert_eq!(
            stdout(&out),
            golden("decision-list-empty.md", &none),
            "{args:?}"
        );
    }
    assert_eq!(
        stdout(&repo.nxs(&["decision", "list"])),
        "{\"decisions\":[]}\n"
    );

    repo.add(SPACES);
    for args in [
        vec!["decision", "list", "--topic", "goals", "--md"],
        vec!["decision", "list", "--ticket", "NEX-16", "--full", "--md"],
        vec!["decision", "list", "--since", "2026-11-16", "--md"],
    ] {
        let out = repo.nxs(&args);
        assert_eq!(out.code, 0, "{args:?}: {}", stdout(&out));
        assert_eq!(
            stdout(&out),
            golden("decision-list-no-match.md", &none),
            "{args:?}"
        );
    }
}

#[test]
fn an_unknown_key_is_not_found_and_since_must_be_a_date() {
    let repo = Repo::new("decision-read-refused");

    for key in [
        "2026-11-01-no-ticket-nothing",
        "0123456789abcdef0123456789abcdef",
    ] {
        let out = repo.nxs(&["decision", "show", key]);
        assert_eq!(out.code, 1);
        assert_eq!(json(&out)["error"]["kind"], "not_found", "{key}");
    }
    let out = repo.nxs(&["decision", "list", "--since", "yesterday"]);
    assert_eq!(out.code, 1);
    assert_eq!(json(&out)["error"]["kind"], "validation");
}

/// An index line as RFC 0003 prints it, from the engine's.
fn line(l: &nexus_flow_facade::DecisionIndexLine) -> Value {
    json!({
        "id": l.id,
        "handle": l.handle,
        "date": l.date,
        "tickets": l.tickets,
        "title": l.title,
        "in_force": l.in_force,
        "on_main": l.on_main,
        "superseded_by": l.superseded_by.iter()
            .map(|s| json!({ "id": s.id, "handle": s.handle }))
            .collect::<Vec<_>>(),
    })
}

#[test]
fn every_filter_prints_what_its_engine_counterpart_returns() {
    let repo = Repo::new("decision-read-parity");
    let one = repo.add(&[
        "--title",
        "One",
        "--topic",
        "store",
        "--ticket",
        "NEX-6 to NEX-8",
        "--date",
        "2026-11-20",
    ]);
    repo.add(&[
        "--title",
        "Two",
        "--topic",
        "nxs",
        "--topic",
        "store",
        "--ticket",
        "NEX-7",
        "--date",
        "2026-11-22",
        "--supersedes",
        one["handle"].as_str().unwrap(),
    ]);
    repo.add(&[
        "--title",
        "Three",
        "--topic",
        "nxs",
        "--ticket",
        "NEX-9",
        "--date",
        "2026-11-24",
    ]);
    let engine = repo.engine();

    for (args, filter) in [
        (vec![], DecisionFilter::default()),
        (
            vec!["--current"],
            DecisionFilter {
                current: true,
                ..DecisionFilter::default()
            },
        ),
        (
            vec!["--ticket", "NEX-7"],
            DecisionFilter {
                ticket: Some("NEX-7".to_owned()),
                ..DecisionFilter::default()
            },
        ),
        (
            vec!["--topic", "nxs", "--since", "2026-11-23"],
            DecisionFilter {
                topic: Some("nxs".to_owned()),
                since: Some("2026-11-23".to_owned()),
                ..DecisionFilter::default()
            },
        ),
    ] {
        let mut argv = vec!["decision", "list"];
        argv.extend_from_slice(&args);
        let printed = json(&repo.nxs(&argv));
        let lines = block_on(engine.decisions(&filter)).unwrap();
        let expected = json!({ "decisions": lines.iter().map(line).collect::<Vec<_>>() });
        assert_eq!(printed, expected, "{args:?}");
        let full = block_on(engine.decisions_full(&filter)).unwrap();
        argv.push("--full");
        let printed = json(&repo.nxs(&argv));
        let ids: Vec<&str> = full.iter().map(|d| d.id.as_str()).collect();
        let printed_ids: Vec<&str> = printed["decisions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["id"].as_str().unwrap())
            .collect();
        assert_eq!(printed_ids, ids, "{args:?} --full");
    }

    let shown = json(&repo.nxs(&["decision", "show", one["handle"].as_str().unwrap()]));
    let read =
        block_on(engine.decision(&DecisionKey::from(one["handle"].as_str().unwrap()))).unwrap();
    assert_eq!(shown["id"], json!(read.id));
    assert_eq!(
        shown["superseded_by"][0]["handle"],
        json!(read.superseded_by[0].handle)
    );
    assert_eq!(shown["topics"], json!(read.topics));
    assert_eq!(
        shown["subjects"].as_array().unwrap().len(),
        read.subjects.len()
    );
}
