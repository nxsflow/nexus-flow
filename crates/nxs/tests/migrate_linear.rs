//! NXS-427: `nxs migrate --from-linear <snapshot> --tag <tag> [--check] [--md]` prints the
//! import's report as JSON, or as Markdown with `--md`; `--check` writes nothing and prints what
//! the engine's check gives; a second import creates nothing; each refusal prints its code; the
//! help names both ways to write the snapshot.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_facade::{Engine, LinearImportOptions};
use serde_json::{json as value, Value};

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

/// A git repository given its space by `nxs init`, and a Linear snapshot beside it.
struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let repo = base.join("repo");
        git(&repo, &["init", "-q", "-b", "main"]);
        fs::write(repo.join("README.md"), "repo\n").unwrap();
        git(&repo, &["add", "."]);
        git(
            &repo,
            &["commit", "-q", "-m", "NXS-1: the first ticket (#3)"],
        );
        let out = nxs(&base, &repo, &["init"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        fs::write(base.join("nxs.json"), snapshot()).unwrap();
        let repo = Repo { base };
        repo.retag_device();
        repo
    }

    /// Gives the device the tag `zy`: `nxs init` picks its tag from its random member id, and an
    /// import refuses a tag the device holds.
    fn retag_device(&self) {
        let list = json(&self.nxs(&["member", "list"]));
        let device = list
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["kind"] == "device")
            .expect("the device that created the space is a member");
        let member = device["member"].as_str().unwrap();
        let out = self.nxs(&["member", "retag", member, "zy"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
    }

    fn repo(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn snapshot(&self) -> String {
        self.base.join("nxs.json").display().to_string()
    }

    fn nxs(&self, args: &[&str]) -> nxs::Outcome {
        nxs(&self.base, &self.repo(), args)
    }

    fn engine(&self) -> Engine {
        block_on(Engine::open_with(
            &self.repo(),
            options(&self.base.join("data")),
        ))
        .unwrap()
    }
}

fn issue(n: u64, kind: &str, title: &str) -> Value {
    value!({
        "id": format!("uuid-{n}"), "identifier": format!("NXS-{n}"), "number": n,
        "url": format!("https://linear.app/nocentraldb/issue/NXS-{n}/slug"),
        "title": title, "description": "Why.", "priority": 1,
        "state": {"name": kind, "type": kind}, "labels": ["needs-owner"], "project": null,
        "parent": null, "assignee": null, "creator": "Ada Example",
        "created_at": "2026-11-01T10:00:00.000Z", "updated_at": "2026-11-02T10:00:00.000Z",
        "completed_at": (kind == "completed").then_some("2026-11-02T10:00:00.000Z"),
        "canceled_at": null, "due_date": null, "relations": [], "comments": []
    })
}

fn snapshot() -> String {
    value!({
        "format": "nexus-flow linear snapshot", "version": 1,
        "exported_at": "2026-12-12T20:00:00Z", "workspace": "nocentraldb",
        "team": {"key": "NXS", "name": "nexus-flow"},
        "issues": [issue(1, "completed", "Done work"), issue(2, "backlog", "Owner: decide")]
    })
    .to_string()
}

fn kind(out: &nxs::Outcome) -> String {
    assert_eq!(out.code, 1, "{}", stdout(out));
    json(out)["error"]["kind"].as_str().unwrap().to_owned()
}

#[test]
fn check_prints_what_the_engine_gives_and_writes_nothing() {
    let repo = Repo::new("linear-check");
    let snapshot = repo.snapshot();

    let out = repo.nxs(&[
        "migrate",
        "--from-linear",
        &snapshot,
        "--tag",
        "nx",
        "--check",
    ]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let printed = json(&out);
    assert_eq!(printed["state"], "checked");
    assert_eq!(printed["tag"], "nx");
    assert_eq!(printed["counts"]["create"], 2);
    assert_eq!(printed["tickets"][1]["key"], "nx.2");
    assert_eq!(printed["tickets"][1]["type"], "question");
    let engine = block_on(repo.engine().migrate_linear_check(LinearImportOptions {
        snapshot: PathBuf::from(&snapshot),
        tag: "nx".to_owned(),
    }))
    .unwrap();
    assert_eq!(printed, serde_json::to_value(engine).unwrap());
    let shown = repo.nxs(&["ticket", "show", "nx.1"]);
    assert_eq!(shown.code, 1, "the check wrote no ticket");
}

#[test]
fn the_import_writes_the_tickets_once() {
    let repo = Repo::new("linear-import");
    let snapshot = repo.snapshot();

    let out = repo.nxs(&["migrate", "--from-linear", &snapshot, "--tag", "nx"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(json(&out)["state"], "imported");
    let shown = repo.nxs(&["ticket", "show", "nx.1"]);
    assert_eq!(shown.code, 0, "{}", stdout(&shown));
    let ticket = json(&shown);
    assert_eq!(ticket["title"], "Done work");
    assert_eq!(ticket["priority"], 0);
    assert_eq!(ticket["type"], "question");
    assert_eq!(ticket["done"], true);

    let again = repo.nxs(&["migrate", "--from-linear", &snapshot, "--tag", "nx"]);

    assert_eq!(again.code, 0, "{}", stdout(&again));
    assert_eq!(json(&again)["counts"]["create"], 0);
    assert_eq!(json(&again)["counts"]["present"], 2);
}

#[test]
fn md_prints_the_report_as_markdown() {
    let repo = Repo::new("linear-md");
    let snapshot = repo.snapshot();

    let out = repo.nxs(&[
        "--md",
        "migrate",
        "--from-linear",
        &snapshot,
        "--tag",
        "nx",
        "--check",
    ]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let md = stdout(&out);
    assert!(
        md.starts_with("# nxs migrate --from-linear: `checked`\n"),
        "{md}"
    );
    assert!(md.contains("\n## Tickets\n"), "{md}");
    assert!(
        md.contains("| `NXS-2` | `nx.2` | question | open |"),
        "{md}"
    );
    assert!(md.contains("\n## Reports\n"), "{md}");
    assert!(md.contains("`owner_title`"), "{md}");
    assert!(md.contains("\n## Not carried\n"), "{md}");
}

#[test]
fn md_counts_one_item_in_the_singular() {
    let repo = Repo::new("linear-md-one");
    let mut one = issue(1, "backlog", "Alone");
    one["comments"] = value!([{
        "id": "c-1", "parent": null, "author": "Ada Example",
        "created_at": "2026-11-01T11:00:00.000Z", "body": "A note."
    }]);
    let snapshot = value!({
        "format": "nexus-flow linear snapshot", "version": 1,
        "exported_at": "2026-12-12T20:00:00Z", "workspace": "nocentraldb",
        "team": {"key": "NXS", "name": "nexus-flow"}, "issues": [one]
    });
    fs::write(repo.base.join("nxs.json"), snapshot.to_string()).unwrap();

    let out = repo.nxs(&[
        "--md",
        "migrate",
        "--from-linear",
        &repo.snapshot(),
        "--tag",
        "nx",
        "--check",
    ]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let md = stdout(&out);
    assert!(md.contains(", 1 issue\n"), "{md}");
    assert!(md.contains("- 1 ticket to create, "), "{md}");
    assert!(md.contains("- 1 note; "), "{md}");
}

#[test]
fn a_refusal_prints_its_code() {
    let repo = Repo::new("linear-refuse");
    let snapshot = repo.snapshot();

    let bad = repo.nxs(&[
        "migrate",
        "--from-linear",
        &snapshot,
        "--tag",
        "N1",
        "--check",
    ]);
    assert_eq!(kind(&bad), "not_a_tag");
    let missing = repo.nxs(&["migrate", "--from-linear", "none.json", "--tag", "nx"]);
    assert_eq!(kind(&missing), "snapshot_invalid");
    let no_tag = repo.nxs(&["migrate", "--from-linear", &snapshot]);
    assert_ne!(no_tag.code, 0, "--tag is required");
}

#[test]
fn the_help_names_both_ways_to_write_the_snapshot() {
    let repo = Repo::new("linear-help");

    let out = repo.nxs(&["migrate", "--help"]);

    let help = stdout(&out);
    assert!(help.contains("--from-linear"), "{help}");
    assert!(help.contains("cargo xtask linear-export"), "{help}");
    assert!(help.contains("LINEAR_API_KEY"), "{help}");
    assert!(help.contains("--tag"), "{help}");
}
