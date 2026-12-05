//! A write into the wrong kind of space (RFC 0001, "The model"; decided by the owner, NXS-225):
//! the CLI prints the store's code for the kind the write needs, `not_a_ticket_space`
//! (RFC 0002), `not_a_repository_space` (RFC 0007) or `not_a_coordination_space`, in the error
//! object. `space_kind_unknown` cannot be reached from the CLI, which writes only into spaces
//! `nexus-flow.toml` names or that carry their kind's marker; `error.rs` tests its mapping.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{json, nxs, scratch, stdout};

/// A repository `nxs init` set up in `base/<folder>`.
fn repo(base: &Path, folder: &str) -> PathBuf {
    let repo = base.join(folder);
    fs::create_dir_all(&repo).unwrap();
    let out = nxs(base, &repo, &["init"]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    repo
}

/// The id `nexus-flow.toml` in `repo` names on the line starting with `key`.
fn space_of(repo: &Path, key: &str) -> String {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with(key)).unwrap();
    line.split('"').nth(1).unwrap().to_owned()
}

/// A checkout whose `nexus-flow.toml` names a coordination space as its repository space.
fn coordination_as_repository(base: &Path) -> PathBuf {
    let first = repo(base, "first");
    let created = nxs(
        base,
        &first,
        &["space", "create-coordination", "--name", "first"],
    );
    assert_eq!(created.code, 0, "{}", stdout(&created));
    let coordination = json(&created)["coordination"].as_str().unwrap().to_owned();
    let wrong = base.join("wrong");
    fs::create_dir_all(&wrong).unwrap();
    let toml: String = fs::read_to_string(first.join("nexus-flow.toml"))
        .unwrap()
        .replace(&space_of(&first, "repository"), &coordination)
        .lines()
        .filter(|l| !l.starts_with("coordination"))
        .map(|l| format!("{l}\n"))
        .collect();
    fs::write(wrong.join("nexus-flow.toml"), toml).unwrap();
    wrong
}

/// Asserts that `out` is the error object with `kind`.
fn refused_with(out: &nxs_v2::Outcome, kind: &str) {
    assert_eq!(out.code, 1, "{}", stdout(out));
    assert_eq!(json(out)["error"]["kind"], kind, "{}", stdout(out));
}

#[test]
fn a_ticket_written_into_a_coordination_space_is_not_a_ticket_space() {
    let base = scratch("wrong-space-ticket");
    let wrong = coordination_as_repository(&base);

    let out = nxs(
        &base,
        &wrong,
        &[
            "ticket",
            "create",
            "--type",
            "feature",
            "--title",
            "Into the wrong space",
            "--description",
            "Why it exists",
        ],
    );

    refused_with(&out, "not_a_ticket_space");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_decision_written_into_a_coordination_space_is_not_a_repository_space() {
    let base = scratch("wrong-space-decision");
    let wrong = coordination_as_repository(&base);

    let out = nxs(
        &base,
        &wrong,
        &[
            "decision",
            "add",
            "--title",
            "Into the wrong space",
            "--why",
            "Because it holds",
            "--instead-of",
            "The option not taken",
            "--topic",
            "spaces",
            "--ticket",
            "NXS-282",
            "--decided-by",
            "Carsten",
        ],
    );

    refused_with(&out, "not_a_repository_space");
    let msg = json(&out)["error"]["msg"].as_str().unwrap().to_owned();
    assert!(msg.contains("decisionsDecision"), "{msg}");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn joining_a_repository_space_as_the_coordination_space_is_not_a_coordination_space() {
    let base = scratch("wrong-space-join");
    let first = repo(&base, "first");
    let second = repo(&base, "second");

    let out = nxs(
        &base,
        &second,
        &[
            "space",
            "join-coordination",
            &space_of(&first, "repository"),
            "--name",
            "second",
        ],
    );

    refused_with(&out, "not_a_coordination_space");
    let msg = json(&out)["error"]["msg"].as_str().unwrap().to_owned();
    assert!(msg.contains("requestsRepository"), "{msg}");
    fs::remove_dir_all(&base).unwrap();
}
