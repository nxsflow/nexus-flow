//! `nxs factory propose <target> --file <path> --why <text> [--ticket <key>]`, `nxs factory
//! proposals [--status <status>]`, `nxs factory proposal <key>`, `nxs factory decline <proposal>
//! --why <text>` and `nxs factory withdraw <proposal>` (RFC 0013, "Commands and the seam"): each
//! prints what its `Engine` counterpart returns, JSON by default and Markdown with `--md`.
//! `--file -` reads standard input.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_facade::testing::factory::write_rule;
use serde_json::{json, Value};

struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let out = nxs(&base, &base.join("repo"), &["init"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        let setup = options(&base.join("data"));
        block_on(write_rule(
            &base.join("repo"),
            &setup.data,
            setup.keys,
            "config",
            "# Config\n\nOne.\n",
            "2026-12-28T10:00:00Z",
        ));
        Repo { base }
    }

    fn dir(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn nxs(&self, args: &[&str]) -> nxs::Outcome {
        nxs(&self.base, &self.dir(), args)
    }

    /// `nxs factory propose config` with the text `markdown` from a file; the proposal printed.
    fn propose(&self, markdown: &str) -> Value {
        fs::write(self.dir().join("proposed.md"), markdown).unwrap();
        let out = self.nxs(&[
            "factory",
            "propose",
            "config",
            "--file",
            "proposed.md",
            "--why",
            "The rule says too little.",
            "--json",
        ]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// `# Config\n\nOne.\n` by its version.
const ONE: &str = "70abb1c607f745b7";

#[test]
fn propose_prints_the_open_proposal() {
    let repo = Repo::new("factory-propose-cli");

    let proposal = repo.propose("# Config\n\nTwo.\n");

    assert_eq!(proposal["target"], "config");
    assert_eq!(proposal["status"], "open");
    assert_eq!(proposal["base_version"], ONE);
    assert_eq!(proposal["body"], "# Config\n\nTwo.\n");
    assert_eq!(proposal["why"], "The rule says too little.");
    assert_eq!(proposal["ticket"], Value::Null);
    assert!(proposal["key"].as_str().unwrap().ends_with(".1"));
}

#[test]
fn propose_reads_the_text_from_standard_input() {
    let repo = Repo::new("factory-propose-stdin");
    let data = repo.base.join("data");
    let argv = [
        "nxs", "factory", "propose", "config", "--file", "-", "--why", "Shorter.", "--json",
    ];

    let out = nxs::run_with_stdin(
        argv,
        &repo.dir(),
        || Ok(options(&data)),
        &mut "# Config\n\nTwo.\n".as_bytes(),
    );

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(json(&out)["body"], "# Config\n\nTwo.\n");
}

#[test]
fn proposals_and_proposal_print_the_list_and_one_with_its_diff() {
    let repo = Repo::new("factory-proposals-cli");
    let one = repo.propose("# Config\n\nTwo.\n")["key"]
        .as_str()
        .unwrap()
        .to_owned();
    let two = repo.propose("# Config\n\nThree.\n")["key"]
        .as_str()
        .unwrap()
        .to_owned();

    let declined = repo.nxs(&["factory", "decline", &one, "--why", "Not now.", "--json"]);
    assert_eq!(declined.code, 0, "{}", stdout(&declined));
    assert_eq!(json(&declined)["status"], "declined");
    assert_eq!(json(&declined)["status_comment"], "Not now.");

    let open = repo.nxs(&["factory", "proposals", "--status", "open", "--json"]);
    assert_eq!(open.code, 0, "{}", stdout(&open));
    let keys: Vec<Value> = json(&open)["proposals"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["key"].clone())
        .collect();
    assert_eq!(keys, [json!(two)]);
    let all = repo.nxs(&["factory", "proposals", "--json"]);
    assert_eq!(json(&all)["proposals"].as_array().unwrap().len(), 2);

    let shown = repo.nxs(&["factory", "proposal", &two, "--json"]);
    assert_eq!(shown.code, 0, "{}", stdout(&shown));
    let shown = json(&shown);
    assert_eq!(shown["key"], two.as_str());
    assert_eq!(shown["current_version"], ONE);
    assert!(shown["diff"].as_str().unwrap().contains("+Three."));
    let md = repo.nxs(&["factory", "proposal", &two, "--md"]);
    assert!(stdout(&md).contains("+Three."), "{}", stdout(&md));

    let withdrawn = repo.nxs(&["factory", "withdraw", &two, "--json"]);
    assert_eq!(withdrawn.code, 0, "{}", stdout(&withdrawn));
    assert_eq!(json(&withdrawn)["status"], "withdrawn");
}

#[test]
fn a_refused_proposal_prints_its_code() {
    let repo = Repo::new("factory-propose-refused");
    fs::write(repo.dir().join("empty.md"), "").unwrap();
    let missing = Path::new("missing.md");

    for (args, code) in [
        (
            vec![
                "factory", "propose", "config", "--file", "empty.md", "--why", "W.", "--json",
            ],
            "factory_proposal_empty",
        ),
        (
            vec![
                "factory",
                "propose",
                "role:owner",
                "--file",
                "empty.md",
                "--why",
                "W.",
                "--json",
            ],
            "factory_target_invalid",
        ),
        (
            vec![
                "factory",
                "propose",
                "config",
                "--file",
                missing.to_str().unwrap(),
                "--why",
                "W.",
                "--json",
            ],
            "io",
        ),
        (
            vec!["factory", "proposal", "zz.9", "--json"],
            "factory_proposal_not_found",
        ),
        (
            vec!["factory", "proposals", "--status", "maybe", "--json"],
            "validation",
        ),
    ] {
        let out = repo.nxs(&args);
        assert_eq!(out.code, 1, "{args:?}");
        assert_eq!(json(&out)["error"]["kind"], code, "{args:?}");
    }
}
