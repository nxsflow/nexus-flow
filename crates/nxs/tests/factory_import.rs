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

/// This repository's decision files, by their path under `factory/`.
fn this_repository_s_decisions() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../factory/decisions");
    let mut files: Vec<(String, String)> = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".md"))
        .map(|name| {
            let text = fs::read_to_string(root.join(&name)).unwrap();
            (format!("decisions/{name}"), text)
        })
        .collect();
    files.sort();
    files
}

#[test]
fn this_repository_s_decisions_import_with_the_index_of_the_decisions_in_force() {
    let owned = this_repository_s_decisions();
    let files: Vec<(&str, String)> = owned.iter().map(|(p, t)| (p.as_str(), t.clone())).collect();
    let repo = Repo::new("factory-import-this-repository-s-decisions", &files);

    let imported = repo.ok(&["factory", "import"]);
    let checked = repo.ok(&["factory", "import", "--check"]);

    let states = states(&imported);
    assert_eq!(states.len(), files.len(), "{imported}");
    assert!(states.iter().all(|(_, s)| s == "imported"), "{imported}");
    assert_eq!(checked["checked"], files.len(), "{checked}");
    // The index `cargo xtask decisions --current` prints: the title of every file that no
    // `Supersedes:` line of another file names, a line naming several separated by commas.
    let superseded: Vec<String> = files
        .iter()
        .flat_map(|(_, text)| text.lines())
        .filter_map(|line| line.strip_prefix("- Supersedes: "))
        .flat_map(|names| names.split(','))
        .map(|name| format!("decisions/{}", name.trim()))
        .collect();
    let mut expected: Vec<String> = files
        .iter()
        .filter(|(path, _)| !superseded.iter().any(|s| s == path))
        .map(|(_, text)| {
            let heading = text.lines().next().unwrap();
            heading.splitn(3, " · ").nth(2).unwrap().trim().to_owned()
        })
        .collect();
    let listed = repo.ok(&["decision", "list", "--current"]);
    let mut current: Vec<String> = listed["decisions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["title"].as_str().unwrap().to_owned())
        .collect();
    expected.sort();
    current.sort();
    assert_eq!(current, expected);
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

const FIRST: &str = "decisions/2026-11-14-no-ticket-the-first-rule.md";
const SECOND: &str = "decisions/2026-11-15-NXS-1-the-second-rule.md";

/// Two decision files, the second superseding the first, as `factory/decisions/` holds them.
fn decisions() -> Vec<(&'static str, String)> {
    vec![
        ("CONFIG.md", "# Config\n\nOne.\n".to_owned()),
        (
            "DECISIONS.md",
            "# Decisions\n\nRead them with cargo xtask.\n".to_owned(),
        ),
        (
            FIRST,
            "# 2026-11-14 · no ticket · The first rule\n\n- Decided by: the owner\n- Why: a \
             reason.\n- Instead of: nothing.\n- Topics: factory\n"
                .to_owned(),
        ),
        (
            SECOND,
            "# 2026-11-15 · NXS-1 · The second rule\n\n- Decided by: the owner\n- Why: a better \
             reason.\n- Instead of: the first rule.\n- Topics: factory, decisions\n- Supersedes: \
             2026-11-14-no-ticket-the-first-rule.md\n\nMore on it.\n"
                .to_owned(),
        ),
    ]
}

#[test]
fn decision_files_are_imported_once_with_their_supersessions_and_check_counts_them() {
    let repo = Repo::new("factory-import-decisions", &decisions());

    let before = repo.fails(&["factory", "import", "--check"]);
    let imported = repo.ok(&["factory", "import"]);

    assert_eq!(
        before["error"]["kind"], "factory_import_differs",
        "{before}"
    );
    let msg = before["error"]["msg"].as_str().unwrap();
    assert!(msg.contains(&format!("factory/{FIRST}")), "{msg}");
    assert_eq!(state_of(&imported, FIRST), "imported", "{imported}");
    assert_eq!(state_of(&imported, SECOND), "imported", "{imported}");
    assert_eq!(
        state_of(&imported, "DECISIONS.md"),
        "not_imported",
        "{imported}"
    );
    let listed = repo.ok(&["decision", "list"]);
    let by_handle = |handle: &str| {
        listed["decisions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["handle"] == handle)
            .unwrap_or_else(|| panic!("{handle} in {listed}"))
            .clone()
    };
    let first = by_handle("2026-11-14-no-ticket-the-first-rule");
    let second = by_handle("2026-11-15-NXS-1-the-second-rule");
    assert_eq!(first["in_force"], false, "{first}");
    assert_eq!(second["in_force"], true, "{second}");
    assert_eq!(second["tickets"], "NXS-1", "{second}");
    let checked = repo.ok(&["factory", "import", "--check"]);
    assert_eq!(checked["checked"], 3, "{checked}");
    assert_eq!(checked["differences"], serde_json::json!([]), "{checked}");

    let again = repo.ok(&["factory", "import", "--skip", SECOND]);
    assert_eq!(state_of(&again, FIRST), "unchanged", "{again}");
    assert_eq!(state_of(&again, SECOND), "skipped", "{again}");
    let listed = repo.ok(&["decision", "list"]);
    assert_eq!(listed["decisions"].as_array().unwrap().len(), 2, "{listed}");
}

#[test]
fn a_decision_file_rfc_0003_would_not_take_refuses_the_import_before_any_text_is_written() {
    let mut files = decisions();
    files.push((
        "decisions/2026-11-16-no-ticket-no-topics.md",
        "# 2026-11-16 · no ticket · No topics\n\n- Decided by: the owner\n- Why: none.\n- \
         Instead of: nothing.\n"
            .to_owned(),
    ));
    let repo = Repo::new("factory-import-decision-refused", &files);
    let before = repo.ok(&["factory", "show", "config"]);

    let failed = repo.fails(&["factory", "import"]);

    assert_eq!(
        failed["error"]["kind"], "factory_import_refused",
        "{failed}"
    );
    let msg = failed["error"]["msg"].as_str().unwrap();
    assert!(
        msg.contains("factory/decisions/2026-11-16-no-ticket-no-topics.md"),
        "{msg}"
    );
    assert_eq!(repo.ok(&["factory", "show", "config"]), before);
    let listed = repo.ok(&["decision", "list"]);
    assert_eq!(listed["decisions"], serde_json::json!([]), "{listed}");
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
