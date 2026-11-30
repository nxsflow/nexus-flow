//! `nxs ticket search <text>` (RFC 0002, "Commands, JSON and the seam"): the tickets whose title,
//! texts or notes hold the text, ignoring case, through `Engine::ticket_search`, printed as
//! `list` prints them: an array of its rows, and its table with `--md`. A note is found by the
//! next search, and deleting the cache under `derived/` changes no byte of the answer.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_seam::Engine;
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

    /// `nxs <args>`, which must succeed, as JSON.
    fn ok(&self, args: &[&str]) -> Value {
        let out = self.nxs(args);
        assert_eq!(out.code, 0, "{args:?}: {}", stdout(&out));
        json(&out)
    }

    /// Creates a ticket titled `title` with `args` besides, and returns its key.
    fn create(&self, title: &str, args: &[&str]) -> String {
        let mut all = vec![
            "ticket",
            "create",
            "--type",
            "feature",
            "--title",
            title,
            "--description",
            "Why it exists",
        ];
        all.extend_from_slice(args);
        self.ok(&all)["key"].as_str().unwrap().to_owned()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn keys(rows: &Value) -> Vec<String> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|r| r["key"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn search_prints_the_rows_of_list_for_what_the_engine_finds() {
    let repo = Repo::new("ticket-search-rows");
    let titled = repo.create("A needle", &["--priority", "P1"]);
    let described = repo.create("Second", &["--design", "NEEDLE here"]);
    repo.create("Nothing", &[]);

    let found = repo.ok(&["ticket", "search", "needle"]);

    let engine = block_on(Engine::open_with(
        &repo.base.join("repo"),
        options(&repo.base.join("data")),
    ))
    .unwrap();
    let engine_keys: Vec<String> = block_on(engine.ticket_search("needle"))
        .unwrap()
        .into_iter()
        .map(|t| t.key)
        .collect();
    assert_eq!(keys(&found), engine_keys);
    assert_eq!(keys(&found), vec![titled.clone(), described]);
    let listed = repo.ok(&["ticket", "list"]);
    let row = listed
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"].as_str() == Some(titled.as_str()))
        .unwrap();
    assert_eq!(&found[0], row, "search prints a ticket as list does");
}

#[test]
fn a_new_note_is_found_by_the_next_search() {
    let repo = Repo::new("ticket-search-note");
    let key = repo.create("First", &[]);
    assert_eq!(
        keys(&repo.ok(&["ticket", "search", "haystack"])),
        Vec::<String>::new()
    );

    repo.ok(&["ticket", "note", &key, "Found in the Haystack"]);

    assert_eq!(keys(&repo.ok(&["ticket", "search", "haystack"])), vec![key]);
}

#[test]
fn deleting_the_cache_changes_no_byte_and_md_prints_lists_table() {
    let repo = Repo::new("ticket-search-cache");
    let key = repo.create("A needle | with a bar", &[]);
    let first = repo.nxs(&["ticket", "search", "needle"]);
    let md = repo.nxs(&["ticket", "search", "needle", "--md"]);
    assert_eq!(md.code, 0, "{}", stdout(&md));
    assert!(
        stdout(&md).starts_with("| key | type | status | priority | title |\n"),
        "{}",
        stdout(&md)
    );
    assert!(stdout(&md).contains(&key));

    fs::remove_dir_all(repo.base.join("data").join("derived")).unwrap();

    assert_eq!(
        stdout(&repo.nxs(&["ticket", "search", "needle"])),
        stdout(&first)
    );
    assert_eq!(
        stdout(&repo.nxs(&["ticket", "search", "needle", "--md"])),
        stdout(&md)
    );
}
