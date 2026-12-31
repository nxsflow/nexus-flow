//! `nxs factory install [--update]` (RFC 0013, "Installing the shipped defaults"): installs the
//! shipped defaults into the repository's factory space, each part with RFC 0006's states, and
//! the merge gate's workflow into `.github/workflows/merge-gate.yml`, the one file it writes.
//! Prints `parts`, each with `part` and `state`, ordered bytewise, and `files` for the workflow.
//! It writes into the factory space, so it opens the device's database, on a person's device.
//! `nxs init` runs it as its last step.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{json, nxs, scratch, stdout};
use serde_json::{json, Value};

const PARTS: [&str; 8] = [
    "config",
    "factory",
    "merge-gate-prompt",
    "merge-gate-rules",
    "merge-gate-schema",
    "role:coder",
    "role:pm",
    "status-note",
];
const WORKFLOW: &str = ".github/workflows/merge-gate.yml";

struct Repo {
    base: PathBuf,
    repo: PathBuf,
}

impl Repo {
    /// A repository `nxs init` gave its space, its factory space and the defaults.
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let repo = base.join("repo");
        let out = nxs(&base, &repo, &["init"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        Repo { base, repo }
    }

    fn nxs(&self, args: &[&str]) -> nxs::Outcome {
        nxs(&self.base, &self.repo, args)
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn parts(state: &str, except: &[(&str, &str)]) -> Value {
    Value::Array(
        PARTS
            .iter()
            .map(|part| {
                let state = except
                    .iter()
                    .find(|(p, _)| p == part)
                    .map_or(state, |(_, s)| s);
                json!({ "part": part, "state": state })
            })
            .collect(),
    )
}

#[test]
fn init_installed_every_part_so_install_finds_each_current() {
    let repo = Repo::new("factory-install");
    assert!(
        repo.repo.join(WORKFLOW).is_file(),
        "init wrote the workflow"
    );

    for args in [
        &["factory", "install"][..],
        &["factory", "install", "--update"],
    ] {
        let out = repo.nxs(args);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        assert_eq!(
            json(&out),
            json!({
                "parts": parts("current", &[]),
                "files": [{ "path": WORKFLOW, "state": "current" }],
            })
        );
    }
    let list = json(&repo.nxs(&["factory", "list"]));
    let listed: Vec<&str> = list["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["target"].as_str().unwrap())
        .collect();
    for part in PARTS {
        assert!(
            listed.contains(&part),
            "{part} is in the factory space: {listed:?}"
        );
    }
}

#[test]
fn a_part_the_team_changed_is_kept_and_a_missing_workflow_written() {
    let repo = Repo::new("factory-install-team");
    fs::write(repo.repo.join("coder.md"), "# Our coder\n").unwrap();
    let out = repo.nxs(&[
        "factory",
        "edit",
        "role:coder",
        "--file",
        "coder.md",
        "--why",
        "Ours.",
    ]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    fs::remove_file(repo.repo.join(WORKFLOW)).unwrap();

    let out = repo.nxs(&["factory", "install", "--update"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(
        json(&out),
        json!({
            "parts": parts("current", &[("role:coder", "team")]),
            "files": [{ "path": WORKFLOW, "state": "written" }],
        })
    );
    let shown = json(&repo.nxs(&["factory", "show", "role:coder"]));
    assert_eq!(shown["markdown"], "# Our coder\n");
}

#[test]
fn markdown_lists_each_part_and_the_workflow_with_its_state() {
    let repo = Repo::new("factory-install-md");

    let out = repo.nxs(&["factory", "install", "--md"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(
        stdout(&out),
        "\
- `config`: current
- `factory`: current
- `merge-gate-prompt`: current
- `merge-gate-rules`: current
- `merge-gate-schema`: current
- `role:coder`: current
- `role:pm`: current
- `status-note`: current
- `.github/workflows/merge-gate.yml`: current
"
    );
}

#[test]
fn outside_a_repository_install_says_to_run_nxs_init_and_writes_nothing() {
    let base = scratch("factory-install-no-repo");
    let repo = base.join("repo");

    let out = nxs(&base, &repo, &["factory", "install"]);

    assert_eq!(out.code, 1);
    assert_eq!(json(&out)["error"]["kind"], "no_workspace");
    assert!(!repo.join(".github").exists());
    let _ = fs::remove_dir_all(&base);
}
