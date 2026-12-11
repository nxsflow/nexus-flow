//! The step from the space into the local file (RFC 0004, "From the space into the local file",
//! "How this keeps the file the truth"): `Engine::genesis_copy` writes an edit made in the space
//! into the working tree's `factory/GENESIS.md`, block by block, where the working tree still
//! holds the block as the base branch has it; every other byte keeps its form, nothing is staged
//! or committed, and the report says `file: written`. A block the working tree changed too is
//! left as it is, with `local_changes`. Every member writes the file, whether or not it writes
//! changes from git.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{block_on, keys, options, scratch};
use nexus_flow_facade::{Engine, GenesisFile, GenesisSpace};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::genesis::{edit_in_space, set_role};

const GENESIS: &str = "factory/GENESIS.md";
/// A file whose spelling the rendering would change (`*` lists), so a rewrite of the whole file
/// would show.
const FIRST: &str = "# GENESIS\n\nWe build nxs.\n\n* Agents read locally.\n* Output is JSON.\n\nThe owner decides.\n";

struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let setup = options(&base.join("data"));
        block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
        let repo = Repo { base };
        repo.git(&["init", "-q", "-b", "main"]);
        repo.write(FIRST);
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "Start"]);
        repo
    }

    fn repo(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn write(&self, text: &str) {
        let path = self.repo().join(GENESIS);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn file(&self) -> String {
        fs::read_to_string(self.repo().join(GENESIS)).unwrap()
    }

    fn git(&self, args: &[&str]) -> String {
        git(&self.repo(), args)
    }

    fn engine(&self) -> Engine {
        block_on(Engine::open_with(
            &self.repo(),
            options(&self.base.join("data")),
        ))
        .unwrap()
    }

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

fn git(dir: &Path, args: &[&str]) -> String {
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
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

#[test]
fn an_edit_in_the_space_is_written_into_the_working_tree_and_nothing_else_changes() {
    let repo = Repo::new("genesis-file-written");
    block_on(repo.engine().genesis_copy()).unwrap();
    block_on(edit_in_space(
        &repo.opened(),
        "The owner decides.",
        "The owner decides, in tickets.",
    ));

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.file, GenesisFile::Written);
    assert_eq!(
        repo.file(),
        FIRST.replace("The owner decides.", "The owner decides, in tickets.")
    );
    assert_eq!(
        repo.git(&["diff", "--cached", "--name-only"]),
        "",
        "nothing is staged"
    );
    assert_eq!(
        repo.git(&["log", "--format=%s"]),
        "Start",
        "nothing is committed"
    );

    let again = block_on(repo.engine().genesis_copy()).unwrap();
    assert_eq!(again.file, GenesisFile::Current);
}

#[test]
fn a_block_the_working_tree_changed_too_is_left_as_it_is() {
    let repo = Repo::new("genesis-file-local");
    block_on(repo.engine().genesis_copy()).unwrap();
    block_on(edit_in_space(
        &repo.opened(),
        "The owner decides.",
        "The owner decides, in tickets.",
    ));
    let local = FIRST.replace("The owner decides.", "The owner decides, always.");
    repo.write(&local);

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.file, GenesisFile::LocalChanges);
    assert_eq!(repo.file(), local);
}

#[test]
fn without_an_edit_in_the_space_the_file_is_current() {
    let repo = Repo::new("genesis-file-current");

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.space, GenesisSpace::Written);
    assert_eq!(copied.file, GenesisFile::Current);
    assert_eq!(repo.file(), FIRST);
}

#[test]
fn a_member_that_writes_nothing_from_git_still_takes_edits_into_its_file() {
    let repo = Repo::new("genesis-file-not-writer");
    block_on(repo.engine().genesis_copy()).unwrap();
    block_on(edit_in_space(
        &repo.opened(),
        "We build nxs.",
        "We build nexus-flow.",
    ));
    block_on(set_role(&repo.opened(), "coder"));

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.space, GenesisSpace::NotWriter);
    assert_eq!(copied.file, GenesisFile::Written);
    assert_eq!(
        repo.file(),
        FIRST.replace("We build nxs.", "We build nexus-flow.")
    );
}

#[test]
fn a_member_whose_git_is_behind_compares_nothing() {
    let repo = Repo::new("genesis-file-behind");
    let start = repo.git(&["rev-parse", "HEAD"]);
    repo.write(&FIRST.replace("nxs", "nexus-flow"));
    repo.git(&["commit", "-q", "-am", "Rename"]);
    block_on(repo.engine().genesis_copy()).unwrap();
    repo.git(&["reset", "-q", "--hard", &start]);

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.space, GenesisSpace::Behind);
    assert_eq!(copied.file, GenesisFile::Skipped);
    assert_eq!(repo.file(), FIRST);
}
