//! `Engine::genesis_copy` and `Engine::genesis` (RFC 0004, "GENESIS in the repository space",
//! "Public surfaces this RFC brings"): the step from git into the space writes the base branch's
//! `factory/GENESIS.md` into the repository space as rich text, and manufakt.io reads it there.
//!
//! Each test builds a checkout whose base branch `main` lives on a remote, `origin`, so the step
//! reads the remote-tracking branch, never the working tree, the index or a local commit nobody
//! pushed. The device is the space's owner and the space has no pm, so the device writes.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{block_on, options, scratch};
use nexus_flow_facade::{Engine, Error, GenesisSpace, GenesisTextError};
use nexus_flow_store::space::init;

const GENESIS: &str = "factory/GENESIS.md";

/// A repository space in `repo/`, which is a git checkout of `origin` (a bare repository beside
/// it) on `main`, with `factory/GENESIS.md` holding `genesis` in its first commit, pushed.
struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str, genesis: &str) -> Repo {
        let base = scratch(test);
        let setup = options(&base.join("data"));
        block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
        let repo = Repo { base };
        git(&repo.base, &["init", "-q", "--bare", "origin.git"]);
        repo.git(&["init", "-q", "-b", "main"]);
        repo.git(&["remote", "add", "origin", "../origin.git"]);
        repo.commit_genesis(genesis, "Start");
        repo.git(&["push", "-q", "origin", "main"]);
        repo
    }

    fn repo(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn git(&self, args: &[&str]) -> String {
        git(&self.repo(), args)
    }

    /// Writes `text` to GENESIS in the working tree and commits it with `title`.
    fn commit_genesis(&self, text: &str, title: &str) -> String {
        let path = self.repo().join(GENESIS);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", title]);
        self.git(&["rev-parse", "HEAD"])
    }

    fn push(&self) {
        self.git(&["push", "-q", "origin", "main"]);
    }

    fn engine(&self) -> Engine {
        block_on(Engine::open_with(
            &self.repo(),
            options(&self.base.join("data")),
        ))
        .unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// Runs git in `dir`, with an identity of its own and no machine configuration; returns stdout,
/// trimmed, and fails the test when git fails.
fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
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

const FIRST: &str =
    "# GENESIS\n\nWe build nxs.\n\n## Principles\n\n- Local reads.\n- Owner decides.\n";

#[test]
fn the_first_copy_writes_the_base_branch_file_into_the_space() {
    let repo = Repo::new("genesis-first", FIRST);
    let pushed = repo.git(&["rev-parse", "HEAD"]);
    // Neither a local commit nobody pushed nor the working tree is the base branch.
    repo.commit_genesis("# Unpushed\n", "Local only");
    fs::write(repo.repo().join(GENESIS), "# Working tree\n").unwrap();
    let engine = repo.engine();

    let copied = block_on(engine.genesis_copy()).unwrap();

    assert_eq!(copied.space, GenesisSpace::Written);
    let genesis = block_on(engine.genesis())
        .unwrap()
        .expect("the space holds GENESIS");
    assert_eq!(
        genesis.markdown,
        "# GENESIS\n\nWe build nxs.\n\n## Principles\n\n- Local reads.\n- Owner decides."
    );
    assert_eq!(genesis.commit, pushed);
    assert_eq!(genesis.subject, "Start");
    assert_eq!(genesis.base, "main");
    assert_eq!(copied.genesis, Some(genesis));
}

#[test]
fn a_commit_that_leaves_genesis_alone_writes_nothing() {
    let repo = Repo::new("genesis-current", FIRST);
    let engine = repo.engine();
    let first = block_on(engine.genesis_copy()).unwrap().genesis.unwrap();
    repo.git(&["commit", "-q", "--allow-empty", "-m", "Elsewhere"]);
    repo.push();

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.space, GenesisSpace::Current);
    assert_eq!(copied.genesis, Some(first));
}

#[test]
fn a_change_of_one_paragraph_reaches_the_body() {
    let repo = Repo::new("genesis-change", FIRST);
    block_on(repo.engine().genesis_copy()).unwrap();
    let changed = FIRST.replace("We build nxs.", "We build nxs, for agents.");
    let commit = repo.commit_genesis(&changed, "NXS-1: say for whom (#9)");
    repo.push();

    let engine = repo.engine();
    let copied = block_on(engine.genesis_copy()).unwrap();

    assert_eq!(copied.space, GenesisSpace::Written);
    let genesis = block_on(engine.genesis()).unwrap().unwrap();
    assert!(genesis.markdown.contains("We build nxs, for agents."));
    assert!(!genesis.markdown.contains("We build nxs.\n"));
    assert_eq!(genesis.commit, commit);
    assert_eq!(genesis.subject, "NXS-1: say for whom (#9)");
}

#[test]
fn a_member_whose_git_is_behind_writes_nothing() {
    let repo = Repo::new("genesis-behind", FIRST);
    let start = repo.git(&["rev-parse", "HEAD"]);
    let newer = repo.commit_genesis(&FIRST.replace("nxs", "nexus-flow"), "Rename");
    repo.push();
    let engine = repo.engine();
    block_on(engine.genesis_copy()).unwrap();
    // This member's view of the base branch goes back to the first commit.
    repo.git(&["update-ref", "refs/remotes/origin/main", &start]);

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.space, GenesisSpace::Behind);
    assert_eq!(copied.genesis.unwrap().commit, newer);
}

#[test]
fn a_base_branch_without_genesis_is_missing() {
    let repo = Repo::new("genesis-missing", FIRST);
    repo.git(&["rm", "-q", GENESIS]);
    repo.git(&["commit", "-q", "-m", "Remove"]);
    repo.push();

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.space, GenesisSpace::Missing);
    assert_eq!(copied.genesis, None);
}

#[test]
fn a_genesis_with_the_mark_or_an_image_is_unsupported_until_noc_902() {
    for (test, text) in [
        (
            "genesis-mark",
            "# GENESIS\n\n## Back to me\n\n<!-- nexus-flow: owner-rules -->\n- A rule.\n",
        ),
        ("genesis-image", "# GENESIS\n\n![logo](logo.png)\n"),
    ] {
        let repo = Repo::new(test, text);
        let engine = repo.engine();

        let copied = block_on(engine.genesis_copy()).unwrap();

        assert_eq!(copied.space, GenesisSpace::Unsupported, "{test}");
        assert_eq!(block_on(engine.genesis()).unwrap(), None, "{test}");
    }
}

#[test]
fn an_engine_without_a_checkout_reads_genesis_and_cannot_copy() {
    let repo = Repo::new("genesis-no-checkout", FIRST);
    let written = block_on(repo.engine().genesis_copy())
        .unwrap()
        .genesis
        .unwrap();
    let space = fs::read_to_string(repo.repo().join("nexus-flow.toml"))
        .unwrap()
        .lines()
        .find_map(|l| l.strip_prefix("repository = \""))
        .unwrap()
        .trim_end_matches('"')
        .parse()
        .unwrap();
    let engine = block_on(Engine::open_space_with(
        space,
        None,
        options(&repo.base.join("data")),
    ))
    .unwrap();

    assert_eq!(block_on(engine.genesis()).unwrap(), Some(written));
    let err = block_on(engine.genesis_copy()).unwrap_err();
    assert!(
        matches!(err, Error::GenesisText(GenesisTextError::NoCheckout)),
        "{err:?}"
    );
}
