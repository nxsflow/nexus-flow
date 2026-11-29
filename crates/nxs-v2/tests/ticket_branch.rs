//! `nxs ticket branch <key>` (RFC 0002, "Ticket ids"): prints the ticket's branch name, the key,
//! a hyphen, and a slug of the title of at most 40 characters, with no person in it, through
//! `Engine::ticket_branch`. JSON prints a record, `{key, branch}`, with the key as the other ticket
//! commands show it; `--md` prints the name alone on its line. The ticket is named by key or object id, and a refusal is v1's error object with
//! RFC 0002's codes.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, nxs, options, scratch, stdout};
use serde_json::Value;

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

    /// Creates a chore titled `title`, assigned to the member nxs runs as, and returns it.
    fn ticket(&self, title: &str) -> Value {
        let out = self.nxs(&[
            "ticket",
            "create",
            "--type",
            "chore",
            "--title",
            title,
            "--description",
            "Why it exists",
        ]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn kind(out: &nxs_v2::Outcome) -> String {
    json(out)["error"]["kind"].as_str().unwrap().to_owned()
}

#[test]
fn branch_prints_the_key_a_hyphen_and_the_slug_of_the_title() {
    let repo = Repo::new("ticket-branch");
    let ticket = repo.ticket("Tickets in NoCentralDB");
    let key = ticket["key"].as_str().unwrap();
    let id = ticket["id"].as_str().unwrap();
    let name = format!("{key}-tickets-in-nocentraldb");

    let by_key = repo.nxs(&["ticket", "branch", key]);
    let by_id = repo.nxs(&["ticket", "branch", id]);
    let md = repo.nxs(&["ticket", "branch", key, "--md"]);

    assert_eq!(by_key.code, 0, "{}", stdout(&by_key));
    assert_eq!(
        json(&by_key),
        serde_json::json!({"key": key, "branch": name})
    );
    assert_eq!(stdout(&by_id), stdout(&by_key), "an object id names it too");
    assert_eq!(md.code, 0, "{}", stdout(&md));
    assert_eq!(stdout(&md), format!("{name}\n"));
}

#[test]
fn branch_cuts_the_slug_to_40_characters_and_folds_letters_outside_ascii() {
    let repo = Repo::new("ticket-branch-cut");
    let ticket = repo.ticket("Größe und Übersicht: print a ticket's branch name with nxs");
    let key = ticket["key"].as_str().unwrap();

    let out = repo.nxs(&["--md", "ticket", "branch", key]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(
        stdout(&out),
        format!("{key}-grosse-und-ubersicht-print-a-ticket-s\n")
    );
}

#[test]
fn branch_of_a_shared_key_uses_the_key_as_stored() {
    let repo = Repo::new("ticket-branch-shared");
    let first = repo.ticket("The first");
    let key = first["key"].as_str().unwrap();
    let setup = options(&repo.base.join("data"));
    let twin = block_on(nexus_flow_seam::testing::ticket_with_key(
        &repo.base.join("repo"),
        &setup.data,
        setup.keys,
        key,
    ));

    let shared = repo.nxs(&["ticket", "branch", key]);
    let by_suffix = repo.nxs(&["--md", "ticket", "branch", &twin]);
    let record = repo.nxs(&["ticket", "branch", &twin]);

    assert_eq!(kind(&shared), "ambiguous_key");
    assert_eq!(by_suffix.code, 0, "{}", stdout(&by_suffix));
    let name = stdout(&by_suffix);
    assert!(
        name.starts_with(&format!("{key}-")) && !name.contains('~'),
        "a branch name carries the stored key, never the shown suffix: {name}"
    );
    assert_eq!(record.code, 0, "{}", stdout(&record));
    assert_eq!(
        json(&record)["key"],
        twin.as_str(),
        "the record's key is the shown key, which names the ticket again"
    );
    assert_eq!(json(&record)["branch"].as_str(), Some(name.trim_end()));
}

#[test]
fn branch_of_an_unknown_key_is_key_not_found() {
    let repo = Repo::new("ticket-branch-unknown");

    let out = repo.nxs(&["ticket", "branch", "zz.999"]);

    assert_ne!(out.code, 0);
    assert_eq!(kind(&out), "key_not_found");
}
