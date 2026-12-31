//! `nxs factory accept <proposal>` and `nxs factory edit <target> --file <path> --why <text>
//! [--ticket <key>]` (RFC 0013, "Commands and the seam"): accept prints the accepted proposal and
//! edit what it wrote, JSON by default and Markdown with `--md`; a conflict is refused with its
//! code and the blocks it names.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_facade::testing::factory::write_rule;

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
            "# Config\n\nOne.\n\nTwo.\n",
            "2026-12-28T10:00:00Z",
        ));
        Repo { base }
    }

    /// A repository `nxs init` set up with the shipped defaults and nothing else, so its history
    /// is in the order the changes were written.
    fn installed(test: &str) -> Repo {
        let base = scratch(test);
        let out = nxs(&base, &base.join("repo"), &["init"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        Repo { base }
    }

    fn nxs(&self, args: &[&str]) -> nxs::Outcome {
        nxs(&self.base, &self.base.join("repo"), args)
    }

    fn write(&self, name: &str, markdown: &str) {
        fs::write(self.base.join("repo").join(name), markdown).unwrap();
    }

    fn propose(&self, markdown: &str) -> String {
        self.write("proposed.md", markdown);
        let out = self.nxs(&[
            "factory",
            "propose",
            "config",
            "--file",
            "proposed.md",
            "--why",
            "Better.",
            "--json",
        ]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)["key"].as_str().unwrap().to_owned()
    }

    fn markdown(&self) -> String {
        let out = self.nxs(&["factory", "show", "config", "--json"]);
        json(&out)["markdown"].as_str().unwrap().to_owned()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn edit_writes_a_person_s_text_with_its_change() {
    let repo = Repo::new("factory-edit-cli");
    repo.write("edited.md", "# Config\n\nOne.\n\nDos.\n");

    let out = repo.nxs(&[
        "factory",
        "edit",
        "config",
        "--file",
        "edited.md",
        "--why",
        "Clearer.",
        "--json",
    ]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let changed = json(&out);
    assert_eq!(changed["target"], "config");
    assert!(changed["previous"].is_string());
    assert_eq!(repo.markdown(), "# Config\n\nOne.\n\nDos.\n");
    let history = json(&repo.nxs(&["factory", "history", "config", "--json"]));
    assert_eq!(history["changes"][0]["why"], "Clearer.");

    // Against the version before the edit, nothing is written (NXS-693).
    let before = changed["previous"].as_str().unwrap();
    let version = changed["version"].as_str().unwrap();
    repo.write("stale.md", "# Config\n\nOne.\n\nTres.\n");
    let stale = repo.nxs(&[
        "factory", "edit", "config", "--file", "stale.md", "--why", "Late.", "--base", before,
        "--json",
    ]);
    assert_ne!(stale.code, 0);
    let refused = json(&stale);
    assert_eq!(refused["error"]["kind"], "factory_version_moved");
    assert!(
        refused["error"]["msg"].as_str().unwrap().contains(version),
        "{refused}"
    );
    assert_eq!(repo.markdown(), "# Config\n\nOne.\n\nDos.\n");
    let current = repo.nxs(&[
        "factory", "edit", "config", "--file", "stale.md", "--why", "Now.", "--base", version,
        "--json",
    ]);
    assert_eq!(current.code, 0, "{}", stdout(&current));
    assert_eq!(repo.markdown(), "# Config\n\nOne.\n\nTres.\n");
    repo.write("edited.md", "# Config\n\nOne.\n\nDos.\n");

    let md = repo.nxs(&[
        "factory",
        "edit",
        "config",
        "--file",
        "edited.md",
        "--why",
        "Again.",
        "--md",
    ]);
    assert_eq!(md.code, 0, "{}", stdout(&md));
    assert!(stdout(&md).contains("config"), "{}", stdout(&md));
}

#[test]
fn accept_merges_a_proposal_and_refuses_a_conflict() {
    let repo = Repo::new("factory-accept-cli");
    let merges = repo.propose("# Config\n\nUno.\n\nTwo.\n");
    let conflicts = repo.propose("# Config\n\nOne.\n\nZwei.\n");
    repo.write("edited.md", "# Config\n\nOne.\n\nDos.\n");
    let out = repo.nxs(&[
        "factory",
        "edit",
        "config",
        "--file",
        "edited.md",
        "--why",
        "Clearer.",
        "--json",
    ]);
    assert_eq!(out.code, 0, "{}", stdout(&out));

    let out = repo.nxs(&["factory", "accept", &merges, "--json"]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(json(&out)["status"], "accepted");
    assert_eq!(repo.markdown(), "# Config\n\nUno.\n\nDos.\n");

    let out = repo.nxs(&["factory", "accept", &conflicts, "--json"]);
    assert_ne!(out.code, 0);
    let refused = json(&out);
    assert_eq!(refused["error"]["kind"], "conflict");
    assert!(
        refused["error"]["msg"].as_str().unwrap().contains("Dos."),
        "{refused}"
    );
    assert_eq!(repo.markdown(), "# Config\n\nUno.\n\nDos.\n");
}

/// A text with a padded Markdown table, as a person's editor writes it: NoCentralDB stores and
/// renders the table without the padding (NXS-674).
const PADDED: &str =
    "# Config\n\nOne.\n\n| Name   | Value |\n|--------|-------|\n| a      | 1     |\n\nTwo.\n";

/// The history of `config` leads back from the text as it stands: nothing unrecorded, and every
/// version it names is shown with `--at`, and no change has a gap.
fn history_leads_back(repo: &Repo) {
    let out = repo.nxs(&["factory", "history", "config", "--json"]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    let history = json(&out);
    assert_eq!(history["unrecorded"], false, "{history}");
    for change in history["changes"].as_array().unwrap() {
        assert_eq!(change["gap"], false, "{history}");
        for version in [&change["version"], &change["previous"]] {
            let Some(version) = version.as_str() else {
                continue;
            };
            let out = repo.nxs(&["factory", "show", "config", "--at", version, "--json"]);
            assert_eq!(out.code, 0, "{version}: {}", stdout(&out));
            assert_eq!(json(&out)["version"], version, "{}", stdout(&out));
        }
    }
}

#[test]
fn an_edit_with_a_padded_table_keeps_the_history_whole() {
    let repo = Repo::installed("factory-edit-padded");
    repo.write("edited.md", PADDED);

    let out = repo.nxs(&[
        "factory",
        "edit",
        "config",
        "--file",
        "edited.md",
        "--why",
        "A table.",
        "--json",
    ]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(
        json(&out)["version"],
        json(&repo.nxs(&["factory", "show", "config", "--json"]))["version"]
    );
    history_leads_back(&repo);
    repo.write("edited.md", &PADDED.replace("Two.", "Dos."));
    let out = repo.nxs(&[
        "factory",
        "edit",
        "config",
        "--file",
        "edited.md",
        "--why",
        "Again.",
        "--json",
    ]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    history_leads_back(&repo);
}

#[test]
fn an_accepted_proposal_with_a_padded_table_keeps_the_history_whole() {
    let repo = Repo::installed("factory-accept-padded");
    let key = repo.propose(PADDED);

    let out = repo.nxs(&["factory", "accept", &key, "--json"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    history_leads_back(&repo);
    let next = repo.propose(&PADDED.replace("Two.", "Dos."));
    let out = repo.nxs(&["factory", "accept", &next, "--json"]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    history_leads_back(&repo);
}

#[test]
fn a_history_an_earlier_version_broke_with_a_padded_table_still_leads_back() {
    // 0.703.0-beta.1 and beta.2 recorded the version of the padded text, while the space holds it
    // unpadded; the change after it starts from the unpadded text.
    let repo = Repo::installed("factory-history-padded");
    let setup = options(&repo.base.join("data"));
    for (markdown, at) in [
        (PADDED.to_owned(), "2099-01-01T10:00:00Z"),
        (PADDED.replace("Two.", "Dos."), "2099-01-02T10:00:00Z"),
    ] {
        block_on(write_rule(
            &repo.base.join("repo"),
            &setup.data,
            setup.keys.clone(),
            "config",
            &markdown,
            at,
        ));
    }
    let history = json(&repo.nxs(&["factory", "history", "config", "--json"]));
    let changes = history["changes"].as_array().unwrap();
    assert_ne!(changes[1]["version"], changes[0]["previous"], "{history}");

    for change in changes {
        for version in [&change["version"], &change["previous"]] {
            let Some(version) = version.as_str() else {
                continue;
            };
            let out = repo.nxs(&["factory", "show", "config", "--at", version, "--json"]);
            assert_eq!(out.code, 0, "{version}: {}", stdout(&out));
            assert_eq!(json(&out)["version"], version, "{}", stdout(&out));
        }
    }
    let at = changes[1]["version"].as_str().unwrap();
    let shown = json(&repo.nxs(&["factory", "show", "config", "--at", at, "--json"]));
    assert_eq!(shown["markdown"], PADDED);
}
