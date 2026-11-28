//! `nxs ticket work` (RFC 0002, "Work links", "Commands, JSON and the seam"): adds a PR, a branch
//! or an artifact to a ticket, or updates its link with the same URL or branch, through
//! `Engine::ticket_work`, and prints the ticket as `nxs ticket show` prints it, with its work
//! links. A refusal is v1's error object and writes nothing.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_seam::{Engine, NewWork};
use serde_json::{json, Value};

const URL: &str = "https://github.com/o/r/pull/7";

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

    fn nxs(&self, args: &[&str]) -> nxs_v2::Outcome {
        nxs(&self.base, &self.base.join("repo"), args)
    }

    fn engine(&self) -> Engine {
        let setup = options(&self.base.join("data"));
        block_on(Engine::open_with(&self.base.join("repo"), setup)).unwrap()
    }

    /// Creates a feature and returns its key.
    fn create(&self) -> String {
        let out = self.nxs(&[
            "ticket",
            "create",
            "--type",
            "feature",
            "--title",
            "Linked",
            "--description",
            "Why it exists",
            "-q",
        ]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        stdout(&out).trim().to_owned()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn work_links_a_pr_and_prints_the_ticket_as_show_prints_it() {
    let repo = Repo::new("ticket-work-pr");
    let key = repo.create();

    let out = repo.nxs(&[
        "ticket", "work", &key, "--pr", URL, "--branch", "b", "--state", "merged", "--commit",
        "0123abcd",
    ]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let printed = json(&out);
    let shown = json(&repo.nxs(&["ticket", "show", &key]));
    assert_eq!(printed, shown);
    let created_at = printed["work"][0]["created_at"].clone();
    assert!(created_at.is_string());
    assert_eq!(
        printed["work"],
        json!([{
            "kind": "pr",
            "url": URL,
            "branch": "b",
            "state": "merged",
            "commit": "0123abcd",
            "on_main": null,
            "created_at": created_at,
        }])
    );
}

#[test]
fn a_second_call_with_the_same_url_updates_the_link() {
    let repo = Repo::new("ticket-work-update");
    let key = repo.create();

    repo.nxs(&["ticket", "work", &key, "--pr", URL]);
    let out = repo.nxs(&["ticket", "work", &key, "--pr", URL, "--state", "closed"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let work = &json(&out)["work"];
    assert_eq!(work.as_array().unwrap().len(), 1);
    assert_eq!(work[0]["state"], "closed");
    assert_eq!(json(&out)["status"], "open");
}

#[test]
fn a_branch_and_an_artifact_are_linked_too_and_listed_in_markdown() {
    let repo = Repo::new("ticket-work-md");
    let key = repo.create();

    repo.nxs(&["ticket", "work", &key, "--branch", "zy.1-linked"]);
    let out = repo.nxs(&[
        "ticket",
        "work",
        &key,
        "--artifact",
        "https://example.com/post",
        "--md",
    ]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let text = stdout(&out);
    assert!(
        text.contains("## Work\n\n- branch zy.1-linked\n- artifact https://example.com/post\n"),
        "{text}"
    );
}

#[test]
fn the_engine_links_work_as_the_command_does() {
    let repo = Repo::new("ticket-work-engine");
    let key = repo.create();
    let engine = repo.engine();
    let work = NewWork {
        pr: Some(URL.to_owned()),
        ..NewWork::default()
    };

    let ticket = block_on(engine.ticket_work(&key, work)).unwrap();

    assert_eq!(ticket.work.len(), 1);
    assert_eq!(ticket.work[0].state.as_deref(), Some("open"));
    assert_eq!(block_on(engine.ticket(&key)).unwrap(), ticket);
}

#[test]
fn a_refused_link_is_a_validation_error_or_key_not_found_and_writes_nothing() {
    let repo = Repo::new("ticket-work-refused");
    let key = repo.create();
    let kind = |out: &nxs_v2::Outcome| -> Value { json(out)["error"]["kind"].clone() };

    for args in [
        vec!["ticket", "work", &key],
        vec!["ticket", "work", &key, "--pr", URL, "--artifact", URL],
        vec!["ticket", "work", &key, "--branch", "b", "--state", "open"],
        vec!["ticket", "work", &key, "--pr", URL, "--state", "done"],
        vec!["ticket", "work", &key, "--pr", URL, "--commit", "xyz"],
    ] {
        let out = repo.nxs(&args);
        assert_ne!(out.code, 0, "{args:?}");
        assert_eq!(kind(&out), "validation", "{args:?}: {}", stdout(&out));
    }
    let unknown = repo.nxs(&["ticket", "work", "zz.99", "--pr", URL]);
    assert_eq!(kind(&unknown), "key_not_found");
    let shown = json(&repo.nxs(&["ticket", "show", &key]));
    assert_eq!(shown["work"], json!([]));
}
