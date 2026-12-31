//! `nxs factory import [--base <ref>] [--check] [--skip <path> …]` (RFC 0013, "Migration";
//! NXS-639): reads `factory/` from the base branch, never the working tree, into the repository's
//! factory space. A part that is missing, or holds a default nexus-flow shipped, gets the file's
//! text with a `factoryChange` of source `import`; a part holding a team's other text gets a
//! proposal instead (`differs`). A skipped file is `skipped`, `GOALS.md` is `not_imported`, and
//! a file the rich text cannot hold is refused before anything is written. `--check` writes
//! nothing and fails while a file differs from the space. The round trip reads this repository's
//! own `factory/`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_facade::same_rendered;
use nexus_flow_facade::testing::genesis::edit_in_space_at;
use serde_json::Value;

/// A repository made by `nxs init`, whose factory space holds the shipped defaults, and a git
/// repository on `main` whose one commit holds `files` under `factory/`.
struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str, files: &[(&str, String)]) -> Repo {
        let base = scratch(test);
        let out = nxs(&base, &base.join("repo"), &["init"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        let repo = Repo { base };
        let _ = fs::remove_dir_all(repo.repo().join("factory"));
        for (path, text) in files {
            let file = repo.repo().join("factory").join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        git(&repo.repo(), &["init", "-q", "-b", "main"]);
        git(&repo.repo(), &["add", "-A"]);
        git(
            &repo.repo(),
            &["commit", "-q", "-m", "NXS-1: the factory (#1)"],
        );
        repo
    }

    fn repo(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn nxs(&self, args: &[&str]) -> nxs::Outcome {
        nxs(&self.base, &self.repo(), args)
    }

    /// `nxs` with `args`, which must succeed, as JSON.
    fn ok(&self, args: &[&str]) -> Value {
        let out = self.nxs(args);
        assert_eq!(out.code, 0, "nxs {args:?}: {}", stdout(&out));
        json(&out)
    }

    /// `nxs` with `args`, which must fail, as JSON.
    fn fails(&self, args: &[&str]) -> Value {
        let out = self.nxs(args);
        assert_ne!(out.code, 0, "nxs {args:?}: {}", stdout(&out));
        json(&out)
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

/// Each file of the report by path, with its state.
fn states(report: &Value) -> Vec<(String, String)> {
    report["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["path"].as_str().unwrap().to_owned(),
                f["state"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn state_of(report: &Value, path: &str) -> String {
    states(report)
        .into_iter()
        .find(|(p, _)| p == path)
        .map(|(_, s)| s)
        .unwrap_or_else(|| panic!("{path} not in {report}"))
}

/// This repository's own `factory/`: its texts, roles and GOALS.
fn this_repository() -> Vec<(&'static str, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../factory");
    [
        "FACTORY.md",
        "CONFIG.md",
        "GENESIS.md",
        "GOALS.md",
        "roles/pm.md",
        "roles/coder.md",
        "roles/coordinator.md",
    ]
    .into_iter()
    .map(|path| (path, fs::read_to_string(root.join(path)).unwrap()))
    .collect()
}

#[test]
fn this_repository_s_factory_round_trips_through_import_check_and_export() {
    let files = this_repository();
    let repo = Repo::new("factory-import-round-trip", &files);
    let commit = git(&repo.repo(), &["rev-parse", "HEAD"]);

    let imported = repo.ok(&["factory", "import", "--skip", "roles/coordinator.md"]);

    assert_eq!(imported["commit"], commit.as_str(), "{imported}");
    assert_eq!(
        states(&imported),
        [
            ("CONFIG.md", "replaced"),
            ("FACTORY.md", "replaced"),
            ("GENESIS.md", "imported"),
            ("GOALS.md", "not_imported"),
            ("roles/coder.md", "replaced"),
            ("roles/coordinator.md", "skipped"),
            ("roles/pm.md", "replaced"),
        ]
        .map(|(p, s)| (p.to_owned(), s.to_owned())),
        "{imported}"
    );
    let checked = repo.ok(&[
        "factory",
        "import",
        "--check",
        "--skip",
        "roles/coordinator.md",
    ]);
    assert_eq!(checked["differences"], serde_json::json!([]), "{checked}");
    assert_eq!(checked["checked"], 5, "{checked}");
    let space_only = checked["space_only"].as_array().unwrap();
    assert!(space_only.contains(&"status-note".into()), "{checked}");
    assert!(!space_only.contains(&"config".into()), "{checked}");

    let out = repo.base.join("exported");
    repo.ok(&["factory", "export", out.to_str().unwrap()]);
    for (path, text) in &files {
        if matches!(*path, "GOALS.md" | "roles/coordinator.md") {
            assert!(!out.join(path).exists(), "{path} is not imported");
            continue;
        }
        let exported = fs::read_to_string(out.join(path)).unwrap();
        assert!(same_rendered(&exported, text), "{path} round-trips");
    }
    let history = repo.ok(&["factory", "history", "config"]);
    assert_eq!(history["changes"][0]["source"], "import", "{history}");
    assert_eq!(
        history["changes"][1]["source"], "shipped-default",
        "{history}"
    );
    let previous = history["changes"][0]["previous"].as_str().unwrap();
    let replaced = repo.ok(&["factory", "show", "config", "--at", previous]);
    assert_eq!(
        replaced["version"], previous,
        "the replaced default stays readable"
    );

    let again = repo.ok(&["factory", "import", "--skip", "roles/coordinator.md"]);
    assert_eq!(state_of(&again, "CONFIG.md"), "unchanged", "{again}");
    assert_eq!(state_of(&again, "roles/pm.md"), "unchanged", "{again}");
}

#[test]
fn a_team_s_other_text_gets_a_proposal_and_check_names_the_file() {
    let config = "# Config\n\nThe file's config.\n".to_owned();
    let repo = Repo::new("factory-import-differs", &[("CONFIG.md", config.clone())]);
    let team = repo.base.join("team.md");
    fs::write(&team, "# Config\n\nThe team's config.\n").unwrap();
    let file = team.to_str().unwrap();
    repo.ok(&[
        "factory",
        "edit",
        "config",
        "--file",
        file,
        "--why",
        "The team writes it",
    ]);

    let imported = repo.ok(&["factory", "import"]);
    let failed = repo.fails(&["factory", "import", "--check"]);

    assert_eq!(state_of(&imported, "CONFIG.md"), "differs", "{imported}");
    let key = imported["files"][0]["proposal"]
        .as_str()
        .unwrap()
        .to_owned();
    let proposal = repo.ok(&["factory", "proposal", &key]);
    assert_eq!(proposal["target"], "config", "{proposal}");
    assert_eq!(proposal["body"], config.as_str(), "{proposal}");
    let shown = repo.ok(&["factory", "show", "config"]);
    assert!(
        shown["markdown"].as_str().unwrap().contains("team"),
        "{shown}"
    );
    assert_eq!(
        failed["error"]["kind"], "factory_import_differs",
        "{failed}"
    );
    let msg = failed["error"]["msg"].as_str().unwrap();
    assert!(msg.contains("factory/CONFIG.md"), "{msg}");

    let again = repo.ok(&["factory", "import"]);
    assert_eq!(state_of(&again, "CONFIG.md"), "differs", "{again}");
    assert_eq!(
        again["files"][0]["proposal"],
        key.as_str(),
        "no second proposal"
    );
}

#[test]
fn a_file_the_rich_text_cannot_hold_is_refused_and_nothing_is_written() {
    let repo = Repo::new(
        "factory-import-refused",
        &[
            ("CONFIG.md", "# Config\n\nFine.\n".to_owned()),
            (
                "FACTORY.md",
                "# Factory\n\nOne.\n\n<div>no</div>\n".to_owned(),
            ),
            (
                "roles/pm.md",
                "# Role: pm\n\n![a picture](pm.png)\n".to_owned(),
            ),
        ],
    );
    let before = repo.ok(&["factory", "show", "config"]);

    let failed = repo.fails(&["factory", "import"]);

    assert_eq!(
        failed["error"]["kind"], "factory_import_refused",
        "{failed}"
    );
    let msg = failed["error"]["msg"].as_str().unwrap();
    assert!(msg.contains("factory/FACTORY.md line 5"), "{msg}");
    assert!(msg.contains("factory/roles/pm.md line 3"), "{msg}");
    assert!(!msg.contains("CONFIG.md"), "{msg}");
    assert_eq!(repo.ok(&["factory", "show", "config"]), before);
}

#[test]
fn import_reads_the_base_branch_not_the_working_tree_and_base_names_another_commit() {
    let repo = Repo::new(
        "factory-import-base",
        &[("CONFIG.md", "# Config\n\nCommitted.\n".to_owned())],
    );
    let first = git(&repo.repo(), &["rev-parse", "HEAD"]);
    fs::write(
        repo.repo().join("factory/CONFIG.md"),
        "# Config\n\nLater.\n",
    )
    .unwrap();
    git(&repo.repo(), &["checkout", "-q", "-b", "work"]);
    git(&repo.repo(), &["commit", "-q", "-am", "NXS-2: later (#2)"]);
    fs::write(
        repo.repo().join("factory/CONFIG.md"),
        "# Config\n\nUnsaved.\n",
    )
    .unwrap();

    let imported = repo.ok(&["factory", "import"]);

    assert_eq!(imported["commit"], first.as_str(), "{imported}");
    let shown = repo.ok(&["factory", "show", "config"]);
    assert!(
        shown["markdown"].as_str().unwrap().contains("Committed"),
        "{shown}"
    );
    let failed = repo.fails(&["factory", "import", "--check", "--base", "work"]);
    assert_eq!(
        failed["error"]["kind"], "factory_import_differs",
        "{failed}"
    );
}

#[test]
fn a_genesis_edited_in_the_repository_space_since_the_commit_is_proposed_not_taken() {
    let genesis = "# GENESIS\n\nWe build nxs.\n".to_owned();
    let repo = Repo::new("factory-import-genesis", &[("GENESIS.md", genesis.clone())]);
    repo.ok(&["genesis", "copy"]);
    let setup = options(&repo.base.join("data"));
    block_on(edit_in_space_at(
        &repo.repo(),
        &setup.data,
        setup.keys.clone(),
        "We build nxs.",
        "We build nexus-flow.",
    ));

    let imported = repo.ok(&["factory", "import"]);

    assert_eq!(state_of(&imported, "GENESIS.md"), "differs", "{imported}");
    let file = &imported["files"][0];
    assert_eq!(
        file["note"], "repository_space_genesis_differs",
        "{imported}"
    );
    let key = file["proposal"].as_str().unwrap().to_owned();
    let proposal = repo.ok(&["factory", "proposal", &key]);
    assert_eq!(proposal["target"], "genesis", "{proposal}");
    assert_eq!(proposal["body"], genesis.as_str(), "{proposal}");
    let shown = repo.nxs(&["factory", "show", "genesis"]);
    assert_ne!(shown.code, 0, "no GENESIS is written: {}", stdout(&shown));
}

#[test]
fn a_genesis_the_repository_space_holds_as_the_file_has_it_is_imported() {
    let genesis = "# GENESIS\n\nWe build nxs.\n".to_owned();
    let repo = Repo::new("factory-import-genesis-same", &[("GENESIS.md", genesis)]);
    repo.ok(&["genesis", "copy"]);

    let imported = repo.ok(&["factory", "import"]);

    assert_eq!(state_of(&imported, "GENESIS.md"), "imported", "{imported}");
    assert!(imported["files"][0].get("note").is_none(), "{imported}");
}
