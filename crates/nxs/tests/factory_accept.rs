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
