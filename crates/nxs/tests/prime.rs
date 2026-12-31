//! `nxs prime` (RFC 0003, "`nxs prime`"): its decisions part is the index of the decisions in
//! force, what `nxs decision list --current` prints, under the key `decisions` in JSON and the
//! heading "Decisions in force" in Markdown, with ` · not yet on main` where it applies. It reads
//! the local copy only, and writes no file. The usage part before it is in `prime_usage.rs`, the
//! role block in `prime_role.rs`.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{json, nxs, scratch, stdout};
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

    fn nxs(&self, args: &[&str]) -> nxs::Outcome {
        nxs(&self.base, &self.base.join("repo"), args)
    }

    /// `nxs decision add` with `args`, which must succeed; returns the decision it printed.
    fn add(&self, args: &[&str]) -> Value {
        let mut argv = vec![
            "decision",
            "add",
            "--why",
            "Because it holds",
            "--instead-of",
            "The option not taken",
            "--decided-by",
            "Carsten",
            "--topic",
            "decisions",
        ];
        argv.extend_from_slice(args);
        let out = self.nxs(&argv);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)
    }

    fn git(&self, args: &[&str]) {
        let out = Command::new("git")
            .arg("-C")
            .arg(self.base.join("repo"))
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
    }

    /// Three decisions, one superseded, and one whose PR is not on main.
    fn with_decisions(test: &str) -> Repo {
        let repo = Repo::new(test);
        repo.git(&["init", "-q", "-b", "main"]);
        repo.git(&["commit", "-q", "--allow-empty", "-m", "Start"]);
        let old = repo.add(&["--title", "The old rule", "--date", "2026-11-20"]);
        repo.add(&[
            "--title",
            "The new rule",
            "--date",
            "2026-11-24",
            "--supersedes",
            old["handle"].as_str().unwrap(),
        ]);
        repo.add(&[
            "--title",
            "A rule whose code is coming",
            "--date",
            "2026-11-25",
            "--pr",
            "https://github.com/acme/app/pull/7",
        ]);
        repo
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn prime_prints_the_lines_of_decision_list_current_under_decisions() {
    let repo = Repo::with_decisions("prime-json");

    let prime = repo.nxs(&["prime"]);
    let list = repo.nxs(&["decision", "list", "--current"]);

    assert_eq!(prime.code, 0, "{}", stdout(&prime));
    let prime = json(&prime);
    assert_eq!(prime["decisions"], json(&list)["decisions"]);
    let titles: Vec<&str> = prime["decisions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["The new rule", "A rule whose code is coming"]);
}

#[test]
fn prime_in_markdown_prints_the_lines_under_decisions_in_force() {
    let repo = Repo::with_decisions("prime-md");

    let prime = repo.nxs(&["--md", "prime"]);
    let list = repo.nxs(&["--md", "decision", "list", "--current"]);

    assert_eq!(prime.code, 0, "{}", stdout(&prime));
    assert!(
        stdout(&prime).ends_with(&format!("\n# Decisions in force\n\n{}", stdout(&list))),
        "the decisions part comes last: {}",
        stdout(&prime)
    );
    assert!(
        stdout(&prime).contains("A rule whose code is coming · not yet on main · "),
        "{}",
        stdout(&prime)
    );
}

#[test]
fn prime_without_decisions_prints_an_empty_part() {
    let repo = Repo::new("prime-empty");

    let prime = stdout(&repo.nxs(&["prime"]));
    let md = stdout(&repo.nxs(&["--md", "prime"]));

    assert!(prime.contains(",\"decisions\":[],\"budget\":{"), "{prime}");
    assert!(md.ends_with("\n# Decisions in force\n"), "{md}");
}

#[test]
fn prime_creates_no_file_in_the_checkout_or_the_data_directory() {
    let repo = Repo::with_decisions("prime-no-file");
    let before = tree(&repo.base);

    for args in [vec!["prime"], vec!["--md", "prime"]] {
        let out = repo.nxs(&args);
        assert_eq!(out.code, 0, "{args:?}: {}", stdout(&out));
    }

    assert_eq!(tree(&repo.base), before);
}

/// Every file and folder under `root`, the checkout's and the data directory's, with each file's
/// bytes, so a file created, deleted or rewritten shows.
fn tree(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut found = BTreeMap::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(root).unwrap().to_path_buf();
            if path.is_dir() {
                found.insert(relative, None);
                todo.push(path);
            } else {
                found.insert(relative, Some(fs::read(&path).unwrap()));
            }
        }
    }
    found
}
