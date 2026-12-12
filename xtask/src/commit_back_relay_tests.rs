//! The relay of each index entry (NXS-445): read from the tag's `Cargo.lock`, never changed once
//! an entry has it, and a stable's is its beta's.

use super::*;
use crate::release_test_repo::Repo;

fn cut() -> Repo {
    let repo = Repo::new("0.700.0");
    repo.write("release-notes/0.700.0.md", "# 0.700.0\n\nDraft.\n");
    let merge = repo.commit("the notes PR");
    repo.git(&["branch", "release/0.700", &merge]);
    repo.remote_branch("main", &merge);
    repo
}

fn on_branch(repo: &Repo, f: impl FnOnce()) {
    repo.git(&["switch", "-q", "release/0.700"]);
    f();
    repo.git(&["switch", "-q", "main"]);
}

fn back(repo: &Repo, tag: &str, date: &str) -> Result<Vec<String>> {
    commit_back(
        repo.root(),
        &Opts {
            tag: tag.to_owned(),
            date: date.to_owned(),
            main: "origin/main".to_owned(),
        },
    )
}

/// Commit what commit-back wrote and move `origin/main` there, as merging its PR does.
fn merge(repo: &Repo, what: &str) {
    let head = repo.commit(what);
    repo.remote_branch("main", &head);
}

fn relay(repo: &Repo, version: &str) -> serde_json::Value {
    let index: serde_json::Value =
        serde_json::from_str(&repo.read("release-notes/index.json")).unwrap();
    index["releases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["version"] == version)
        .unwrap_or_else(|| panic!("{version} is not indexed"))
        .get("relay")
        .cloned()
        .unwrap_or(serde_json::Value::Null)
}

fn needs(ncdb_relay: &str) -> serde_json::Value {
    serde_json::json!({"ncdb_relay": ncdb_relay, "protocol": 1})
}

#[test]
fn a_beta_takes_its_relay_from_the_lock_at_its_tag_not_from_main() {
    let repo = cut();
    on_branch(&repo, || repo.tag("v0.700.0-beta.1"));
    // main pins an ncdb-relay no release was built with.
    repo.pin_relay("0.4.0-beta.2");
    merge(&repo, "main moves its pin");
    back(&repo, "v0.700.0-beta.1", "2026-12-11").unwrap();
    assert_eq!(relay(&repo, "0.700.0-beta.1"), needs("0.5.0-beta.2"));
}

#[test]
fn a_rerun_keeps_the_relay_and_an_entry_with_another_relay_is_refused() {
    let repo = cut();
    on_branch(&repo, || repo.tag("v0.700.0-beta.1"));
    back(&repo, "v0.700.0-beta.1", "2026-12-11").unwrap();
    merge(&repo, "Beta v0.700.0-beta.1: index");
    let before = repo.read("release-notes/index.json");

    assert_eq!(
        back(&repo, "v0.700.0-beta.1", "2026-12-11").unwrap(),
        ["v0.700.0-beta.1 is already indexed"]
    );
    assert_eq!(repo.read("release-notes/index.json"), before);

    // Someone edits the published value on main: a re-run neither restores nor accepts it.
    repo.write(
        "release-notes/index.json",
        &before.replace("0.5.0-beta.2", "0.5.0"),
    );
    merge(&repo, "an edited relay");
    let err = format!(
        "{:#}",
        back(&repo, "v0.700.0-beta.1", "2026-12-11").unwrap_err()
    );
    assert!(err.contains("already lists 0.700.0-beta.1"), "{err}");
    assert_eq!(repo.git(&["status", "--porcelain"]), "", "nothing written");
}

#[test]
fn an_entry_indexed_without_a_relay_keeps_none() {
    let repo = cut();
    on_branch(&repo, || repo.tag("v0.700.0-beta.1"));
    repo.write(
        "release-notes/index.json",
        "{\"releases\": [{\"version\": \"0.700.0-beta.1\", \"stage\": \"beta\", \"tag\": \
         \"v0.700.0-beta.1\", \"date\": \"2026-12-11\"}]}\n",
    );
    merge(&repo, "indexed before NXS-445");
    assert_eq!(
        back(&repo, "v0.700.0-beta.1", "2026-12-11").unwrap(),
        ["v0.700.0-beta.1 is already indexed"]
    );
    assert_eq!(relay(&repo, "0.700.0-beta.1"), serde_json::Value::Null);
}

#[test]
fn a_tag_whose_ncdb_relay_has_no_checked_protocol_is_refused() {
    let repo = cut();
    on_branch(&repo, || repo.tag("v0.700.0-beta.1"));
    back(&repo, "v0.700.0-beta.1", "2026-12-11").unwrap();
    merge(&repo, "Beta v0.700.0-beta.1: index");
    on_branch(&repo, || {
        repo.pin_relay("0.5.0-beta.3");
        repo.commit("the pin moves on the branch");
        repo.tag("v0.700.0-beta.2");
    });
    let err = format!(
        "{:#}",
        back(&repo, "v0.700.0-beta.2", "2026-12-18").unwrap_err()
    );
    assert!(
        err.contains("0.5.0-beta.3"),
        "no protocol is known for it: {err}"
    );
    assert_eq!(repo.git(&["status", "--porcelain"]), "", "nothing written");
}

#[test]
fn indexing_a_new_tag_keeps_the_relay_of_every_entry_there() {
    let repo = cut();
    // An older line, indexed with a relay no row of PROTOCOLS names any more: it is kept as is.
    repo.write(
        "release-notes/index.json",
        "{\"releases\": [{\"version\": \"0.699.0\", \"stage\": \"release\", \"tag\": \
         \"v0.699.0\", \"date\": \"2026-12-01\", \"relay\": {\"ncdb_relay\": \"0.3.0\", \
         \"protocol\": 1}}]}\n",
    );
    merge(&repo, "an older line");
    on_branch(&repo, || repo.tag("v0.700.0-beta.1"));
    back(&repo, "v0.700.0-beta.1", "2026-12-11").unwrap();
    assert_eq!(relay(&repo, "0.699.0"), needs("0.3.0"));
    assert_eq!(relay(&repo, "0.700.0-beta.1"), needs("0.5.0-beta.2"));
}

#[test]
fn a_stable_carries_the_relay_of_its_last_beta() {
    let repo = cut();
    on_branch(&repo, || {
        repo.tag("v0.700.0-beta.1");
        repo.write("release-notes/0.700.0.md", "# 0.700.0\n\nCurated.\n");
        repo.commit("final notes");
        repo.tag("v0.700.0");
    });
    back(&repo, "v0.700.0-beta.1", "2026-12-11").unwrap();
    merge(&repo, "Beta v0.700.0-beta.1: index");
    back(&repo, "v0.700.0", "2026-12-20").unwrap();
    assert_eq!(relay(&repo, "0.700.0"), relay(&repo, "0.700.0-beta.1"));
    assert_eq!(relay(&repo, "0.700.0"), needs("0.5.0-beta.2"));
}

#[test]
fn a_stable_whose_lock_pins_another_relay_than_its_last_beta_is_refused() {
    let repo = cut();
    on_branch(&repo, || repo.tag("v0.700.0-beta.1"));
    // The beta was indexed with a relay other than the one the stable's lock pins.
    repo.write(
        "release-notes/index.json",
        "{\"releases\": [{\"version\": \"0.700.0-beta.1\", \"stage\": \"beta\", \"tag\": \
         \"v0.700.0-beta.1\", \"date\": \"2026-12-11\", \"relay\": {\"ncdb_relay\": \
         \"0.4.0-beta.2\", \"protocol\": 1}}]}\n",
    );
    merge(&repo, "Beta v0.700.0-beta.1: index");
    on_branch(&repo, || repo.tag("v0.700.0"));
    let err = format!("{:#}", back(&repo, "v0.700.0", "2026-12-20").unwrap_err());
    assert!(
        err.contains("0.700.0-beta.1") && err.contains("0.4.0-beta.2"),
        "{err}"
    );
    assert_eq!(repo.git(&["status", "--porcelain"]), "", "nothing written");
}

#[test]
fn a_tag_whose_lock_pins_no_ncdb_relay_is_refused() {
    let repo = cut();
    on_branch(&repo, || {
        let lock = repo.read("Cargo.lock");
        let cut_at = lock.find("\n[[package]]\nname = \"ncdb-relay\"").unwrap();
        repo.write("Cargo.lock", &lock[..cut_at]);
        repo.commit("no relay");
        repo.tag("v0.700.0-beta.1");
    });
    let err = format!(
        "{:#}",
        back(&repo, "v0.700.0-beta.1", "2026-12-11").unwrap_err()
    );
    assert!(
        err.contains("ncdb-relay") && err.contains("v0.700.0-beta.1"),
        "{err}"
    );
    assert_eq!(repo.git(&["status", "--porcelain"]), "", "nothing written");
}
