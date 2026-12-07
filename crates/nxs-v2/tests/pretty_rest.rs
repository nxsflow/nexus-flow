//! NXS-333, G1: the other commands in a terminal. A write is one `✓` line, a record its fields
//! aligned; `nxs repository list` the name and a short space id; `nxs account identity` the bare
//! identity, for a relay's allowlist.

mod common;

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use common::{json, nxs, nxs_on, scratch, stdout};
use nxs_v2::Terminal;

/// A terminal 100 columns wide, with `NO_COLOR` set.
fn terminal() -> Terminal {
    Terminal::new(true, Some(100), |name| {
        (name == "NO_COLOR").then(|| OsString::from("1"))
    })
}

/// A repository given its space by `nxs init`.
struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let repo = Repo {
            base: scratch(test),
        };
        let out = repo.nxs(&["init"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        repo
    }

    fn nxs(&self, args: &[&str]) -> nxs_v2::Outcome {
        nxs(&self.base, &self.base.join("repo"), args)
    }

    fn pretty(&self, args: &[&str]) -> String {
        let out = nxs_on(terminal(), &self.base, &self.base.join("repo"), args);
        assert_eq!(out.code, 0, "{}", common::stderr(&out));
        stdout(&out)
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn space_repository_and_goal_print_for_a_person() {
    let repo = Repo::new("pretty-rest");

    let created = repo.pretty(&["space", "create-coordination", "--name", "app"]);
    let listed = json(&repo.nxs(&["repository", "list"]));
    let repositories = repo.pretty(&["repository", "list"]);
    let goal = repo.pretty(&["goal", "add", "--title", "Keys rotate", "--focus"]);

    let space = listed[0]["space"].as_str().unwrap();
    let coordination = fs::read_to_string(repo.base.join("repo/nexus-flow.toml")).unwrap();
    assert!(
        created.starts_with("✓ created the coordination space "),
        "{created}"
    );
    let first = created.lines().next().unwrap();
    let id = first.rsplit(' ').next().unwrap();
    assert!(coordination.contains(id), "{coordination}");
    assert!(
        created.contains(&format!(
            "\n  repository  app\n  space       {}…\n",
            &space[..4]
        )),
        "{created}"
    );
    assert_eq!(repositories, format!("app  {}…\n", &space[..4]));
    assert!(goal.starts_with("✓ added goal "), "{goal}");
    assert!(goal.contains("\n  title   Keys rotate\n"), "{goal}");
    assert!(goal.contains("\n  status  focus, position 1\n"), "{goal}");
}

#[test]
fn account_identity_prints_the_bare_identity() {
    let repo = Repo::new("pretty-identity");
    let identity = json(&repo.nxs(&["account", "identity"]))["account_identity"]
        .as_str()
        .unwrap()
        .to_owned();

    assert_eq!(
        repo.pretty(&["account", "identity"]),
        format!("{identity}\n")
    );
}
