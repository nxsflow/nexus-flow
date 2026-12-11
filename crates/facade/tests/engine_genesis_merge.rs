//! `Engine::genesis_copy` (RFC 0004, "From git into the space", "One writer from git"): a change
//! from git is merged onto the body as it stands, so an edit made in the space and a change of
//! another block on the base branch both end up in the body, and a change the body already holds
//! is not written twice; only pm, or the owner's devices where the space has no pm, write changes
//! from git, and every other member's step reports `not_writer`.
//!
//! The checkout has no remote, so its local branch `main` is the base branch. An edit made in the
//! space is made as manufakt.io's editor makes one, through the store's test helper.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{block_on, keys, options, scratch};
use nexus_flow_facade::{Engine, GenesisSpace};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::genesis::{edit_in_space, set_role};

const GENESIS: &str = "factory/GENESIS.md";
const FIRST: &str = "# GENESIS\n\nWe build nxs.\n\nAgents read locally.\n\nThe owner decides.\n";

/// A repository space in `repo/`, a git repository on `main` without a remote, with GENESIS
/// holding `FIRST` in its first commit.
struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let setup = options(&base.join("data"));
        block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
        let repo = Repo { base };
        git(&repo.repo(), &["init", "-q", "-b", "main"]);
        repo.commit_genesis(FIRST, "Start");
        repo
    }

    fn repo(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn commit_genesis(&self, text: &str, title: &str) {
        let path = self.repo().join(GENESIS);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        git(&self.repo(), &["add", "-A"]);
        git(&self.repo(), &["commit", "-q", "-m", title]);
    }

    fn engine(&self) -> Engine {
        block_on(Engine::open_with(
            &self.repo(),
            options(&self.base.join("data")),
        ))
        .unwrap()
    }

    /// The repository's spaces as the store opens them, for the test helpers.
    fn opened(&self) -> Opened {
        let data = options(&self.base.join("data")).data;
        block_on(opened::repository(&self.repo(), &data, keys(&data))).unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn an_edit_in_the_space_and_a_change_of_another_block_both_end_up_in_the_body() {
    let repo = Repo::new("genesis-merge-both");
    block_on(repo.engine().genesis_copy()).unwrap();
    block_on(edit_in_space(
        &repo.opened(),
        "The owner decides.",
        "The owner decides, in tickets.",
    ));
    repo.commit_genesis(
        &FIRST.replace("We build nxs.", "We build nexus-flow."),
        "Rename",
    );

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.space, GenesisSpace::Written);
    assert_eq!(
        copied.genesis.unwrap().markdown,
        "# GENESIS\n\nWe build nexus-flow.\n\nAgents read locally.\n\nThe owner decides, in tickets."
    );
}

#[test]
fn a_change_that_reached_the_base_branch_from_the_space_is_not_written_twice() {
    let repo = Repo::new("genesis-merge-twice");
    block_on(repo.engine().genesis_copy()).unwrap();
    block_on(edit_in_space(
        &repo.opened(),
        "Agents read locally.",
        "Agents read locally and fast.",
    ));
    repo.commit_genesis(
        &FIRST.replace("Agents read locally.", "Agents read locally and fast."),
        "Take the edit from the space",
    );

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.space, GenesisSpace::Current);
    let genesis = copied.genesis.unwrap();
    assert_eq!(
        genesis
            .markdown
            .matches("Agents read locally and fast.")
            .count(),
        1
    );
    assert_eq!(genesis.subject, "Take the edit from the space");
}

#[test]
fn a_member_that_is_neither_pm_nor_the_owner_writes_nothing_from_git() {
    let repo = Repo::new("genesis-merge-not-writer");
    block_on(set_role(&repo.opened(), "coder"));

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.space, GenesisSpace::NotWriter);
    assert_eq!(copied.genesis, None);
}

#[test]
fn pm_writes_changes_from_git() {
    let repo = Repo::new("genesis-merge-pm");
    block_on(set_role(&repo.opened(), "pm"));

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.space, GenesisSpace::Written);
}
