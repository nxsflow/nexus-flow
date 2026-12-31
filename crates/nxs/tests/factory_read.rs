//! `nxs factory list`, `nxs factory show <target> [--at <version>]` and `nxs factory history
//! <target>` (RFC 0013, "Commands and the seam"): each prints what its `Engine` counterpart
//! returns, JSON by default and Markdown with `--md`. A target that names no part, a part without
//! a text and a version no change knows are refused with their codes.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_facade::testing::factory::{init_without_defaults, write_rule};
use serde_json::json;

struct Repo {
    base: PathBuf,
}

impl Repo {
    /// A repository with its space and an empty factory space: `nxs init` would fill it with
    /// the shipped defaults.
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let setup = options(&base.join("data"));
        block_on(init_without_defaults(
            &base.join("repo"),
            &setup.data,
            setup.keys,
        ));
        Repo { base }
    }

    fn write(&self, target: &str, markdown: &str, at: &str) {
        let setup = options(&self.base.join("data"));
        block_on(write_rule(
            &self.base.join("repo"),
            &setup.data,
            setup.keys,
            target,
            markdown,
            at,
        ));
    }

    fn nxs(&self, args: &[&str]) -> nxs::Outcome {
        nxs(&self.base, &self.base.join("repo"), args)
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// `# Config\n\nOne.\n` and `# Config\n\nTwo.\n`, by their versions.
const ONE: &str = "70abb1c607f745b7";
const TWO: &str = "f61d5d971eb18eb2";

fn repo_with_config(test: &str) -> Repo {
    let repo = Repo::new(test);
    repo.write("config", "# Config\n\nOne.\n", "2026-12-28T10:00:00Z");
    repo.write("config", "# Config\n\nTwo.\n", "2026-12-28T11:00:00Z");
    repo
}

#[test]
fn list_prints_every_part_with_its_version_last_change_and_open_proposal() {
    let repo = repo_with_config("factory-list");

    let out = repo.nxs(&["factory", "list", "--json"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(
        json(&out),
        json!({"parts": [{
            "target": "config",
            "version": TWO,
            "changed_at": "2026-12-28T11:00:00Z",
            "changed_by": "a member",
            "open": null,
        }]})
    );
    let md = repo.nxs(&["factory", "list", "--md"]);
    assert_eq!(md.code, 0);
    assert!(stdout(&md).contains(&format!("| config | {TWO} | 2026-12-28T11:00:00Z |")));
}

#[test]
fn show_prints_a_text_as_it_stands_or_at_an_earlier_version() {
    let repo = repo_with_config("factory-show");

    let now = repo.nxs(&["factory", "show", "config", "--json"]);
    assert_eq!(now.code, 0, "{}", stdout(&now));
    assert_eq!(
        json(&now),
        json!({
            "target": "config",
            "version": TWO,
            "source": "factory_space",
            "current": true,
            "markdown": "# Config\n\nTwo.\n",
        })
    );

    let earlier = repo.nxs(&["factory", "show", "config", "--at", ONE, "--md"]);
    assert_eq!(earlier.code, 0, "{}", stdout(&earlier));
    assert_eq!(
        stdout(&earlier),
        "# Config\n\nOne.\n",
        "--md prints the text itself"
    );
}

#[test]
fn history_prints_the_changes_newest_first() {
    let repo = repo_with_config("factory-history");

    let out = repo.nxs(&["factory", "history", "config", "--json"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let history = json(&out);
    assert_eq!(history["target"], "config");
    assert_eq!(history["version"], TWO);
    assert_eq!(history["unrecorded"], false);
    let changes = history["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 2);
    assert_eq!(changes[0]["version"], TWO);
    assert_eq!(changes[0]["previous"], ONE);
    assert_eq!(changes[0]["gap"], false);
    assert_eq!(changes[1]["previous"], json!(null));
    assert_eq!(changes[0]["why"], "A rule of the test.");
    assert!(changes[0]["diff"].as_str().unwrap().contains("+Two."));
    let md = repo.nxs(&["factory", "history", "config", "--md"]);
    assert_eq!(md.code, 0);
    assert!(stdout(&md).contains("+Two."), "{}", stdout(&md));
}

#[test]
fn a_target_without_a_text_or_a_version_no_change_knows_is_refused_with_its_code() {
    let repo = repo_with_config("factory-refused");

    for (args, code) in [
        (
            &["factory", "show", "nonsense", "--json"][..],
            "factory_target_invalid",
        ),
        (
            &["factory", "show", "role:coder", "--json"][..],
            "factory_part_missing",
        ),
        (
            &[
                "factory",
                "show",
                "config",
                "--at",
                "0000000000000000",
                "--json",
            ][..],
            "factory_version_missing",
        ),
        (
            &["factory", "history", "factory", "--json"][..],
            "factory_part_missing",
        ),
    ] {
        let out = repo.nxs(args);
        assert_eq!(out.code, 1, "{args:?}");
        assert_eq!(json(&out)["error"]["kind"], code, "{args:?}");
    }
}
