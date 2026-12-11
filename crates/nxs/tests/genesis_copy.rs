//! `nxs genesis copy` and the step in `nxs sync` (RFC 0004, "GENESIS in the repository space",
//! "Output"): the step from git into the space prints `space`, `path` and `genesis`, the body's
//! fields without its text, in the RFC's order, as JSON by default and in one line with `--md`;
//! `nxs sync` prints the same report under `genesis`, after it has synced.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_facade::testing::genesis::edit_in_space_at;
use nexus_flow_facade::testing::relay::Relay;

const GENESIS: &str = "factory/GENESIS.md";

/// A repository made by `nxs init` in `repo/`, a git repository on `main` without a remote whose
/// one commit holds a GENESIS the rich text can hold (the template's carries the mark).
struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let out = nxs(&base, &base.join("repo"), &["init"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        let repo = Repo { base };
        fs::write(repo.repo().join(GENESIS), "# GENESIS\n\nWe build nxs.\n").unwrap();
        git(&repo.repo(), &["init", "-q", "-b", "main"]);
        git(&repo.repo(), &["add", "-A"]);
        git(&repo.repo(), &["commit", "-q", "-m", "NXS-1: GENESIS (#1)"]);
        repo
    }

    fn repo(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn nxs(&self, args: &[&str]) -> nxs::Outcome {
        nxs(&self.base, &self.repo(), args)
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
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Whether `keys` appear in `text` in this order, each as a JSON key.
fn in_order(text: &str, keys: &[&str]) -> bool {
    let at: Vec<usize> = keys
        .iter()
        .map(|k| text.find(&format!("\"{k}\":")).unwrap_or(usize::MAX))
        .collect();
    at.windows(2).all(|w| w[0] < w[1]) && at.iter().all(|&i| i != usize::MAX)
}

#[test]
fn nxs_genesis_copy_prints_the_step_and_the_body_without_its_text() {
    let repo = Repo::new("genesis-copy-json");
    let head = git(&repo.repo(), &["rev-parse", "HEAD"]);

    let out = repo.nxs(&["genesis", "copy"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let report = json(&out);
    let text = stdout(&out);
    assert!(in_order(&text, &["space", "path", "genesis"]), "{text}");
    assert_eq!(report["space"], "written");
    assert_eq!(report["path"], GENESIS);
    let genesis = &report["genesis"];
    assert!(
        in_order(
            &text,
            &[
                "commit",
                "committed_at",
                "subject",
                "base",
                "copied_at",
                "author"
            ]
        ),
        "{text}"
    );
    assert!(
        genesis.get("markdown").is_none(),
        "the report leaves out the text"
    );
    assert_eq!(genesis["commit"], head.as_str());
    assert_eq!(genesis["subject"], "NXS-1: GENESIS (#1)");
    assert_eq!(genesis["base"], "main");

    let again = repo.nxs(&["genesis", "copy", "--md"]);
    assert_eq!(
        stdout(&again),
        format!(
            "- factory/GENESIS.md in the space: current, from `{}` (NXS-1: GENESIS (#1))\n",
            &head[..12]
        )
    );
}

#[test]
fn nxs_sync_writes_genesis_and_prints_the_step_under_genesis() {
    let repo = Repo::new("genesis-copy-sync");
    let setup = options(&repo.base.join("data"));
    let relay = block_on(Relay::allowing(&setup.data, setup.keys));

    let out = repo.nxs(&["sync", "--relay", &relay.url(), "--timeout", "30"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let status = json(&out);
    assert_eq!(status["genesis"]["space"], "written", "{status}");
    assert_eq!(status["unconfirmed"], 0, "{status}");
    let copied = json(&repo.nxs(&["genesis", "copy"]));
    assert_eq!(copied["space"], "current");
}

#[test]
fn the_report_says_when_an_edit_from_the_space_was_written_into_the_working_tree() {
    let repo = Repo::new("genesis-copy-file");
    repo.nxs(&["genesis", "copy"]);
    let setup = options(&repo.base.join("data"));
    block_on(edit_in_space_at(
        &repo.repo(),
        &setup.data,
        setup.keys.clone(),
        "We build nxs.",
        "We build nexus-flow.",
    ));

    let out = repo.nxs(&["genesis", "copy", "--md"]);

    assert!(
        stdout(&out)
            .contains("- factory/GENESIS.md: edits from the space written into the working tree\n"),
        "{}",
        stdout(&out)
    );
    assert_eq!(
        fs::read_to_string(repo.repo().join(GENESIS)).unwrap(),
        "# GENESIS\n\nWe build nexus-flow.\n"
    );
    let again = repo.nxs(&["genesis", "copy"]);
    let text = stdout(&again);
    assert!(
        in_order(&text, &["space", "file", "path", "genesis"]),
        "{text}"
    );
    assert_eq!(json(&again)["file"], "current");
}
