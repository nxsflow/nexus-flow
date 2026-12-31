//! `nxs factory export <dir>` (RFC 0013, "Where each part goes", "Commands and the seam";
//! NXS-639): writes every text of the factory space as a file into a directory, where
//! `factory/` holds it: FACTORY.md, CONFIG.md, status-note.md, the merge gate's three files (its
//! rules and schema as the TOML and JSON inside their part's fenced block),
//! GENESIS.md and each role, with its `prime` block as front matter, under `roles/`. It replaces a
//! file already there, and `nxs` never reads the directory back.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_facade::testing::factory::{init_without_defaults, write_rule};

struct Repo {
    base: PathBuf,
}

impl Repo {
    /// A repository with its space and an empty factory space.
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

    fn write(&self, target: &str, markdown: &str) {
        let setup = options(&self.base.join("data"));
        block_on(write_rule(
            &self.base.join("repo"),
            &setup.data,
            setup.keys,
            target,
            markdown,
            "2026-12-30T10:00:00Z",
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

const CONFIG: &str = "# Config\n\n| Setting | Value |\n| --- | --- |\n| Lanes | 2 |\n";
const GENESIS: &str = "# GENESIS\n\nWhat the product is for.\n";
const CODER: &str = "---\nprime:\n  genesis: pointer\n---\n\n# Role: coder\n\nWrite the code.\n";
const GATE: &str = "[gate]\nmodel = \"a model\"\n";

#[test]
fn export_writes_every_text_where_factory_holds_it() {
    let repo = Repo::new("factory-export");
    repo.write("config", CONFIG);
    repo.write("genesis", GENESIS);
    let role = repo.base.join("coder.md");
    fs::write(&role, CODER).unwrap();
    let edited = repo.nxs(&[
        "factory",
        "edit",
        "role:coder",
        "--file",
        role.to_str().unwrap(),
        "--why",
        "A test writes the coder's role",
    ]);
    assert_eq!(edited.code, 0, "{}", stdout(&edited));
    repo.write("merge-gate-rules", &format!("```toml\n{GATE}```\n"));
    let dir = repo.base.join("exported");

    let out = repo.nxs(&["factory", "export", dir.to_str().unwrap()]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let files: Vec<(String, String)> = json(&out)["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["path"].as_str().unwrap().to_owned(),
                f["target"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        files,
        [
            ("CONFIG.md".to_owned(), "config".to_owned()),
            ("GENESIS.md".to_owned(), "genesis".to_owned()),
            (
                "merge-gate/gate.toml".to_owned(),
                "merge-gate-rules".to_owned()
            ),
            ("roles/coder.md".to_owned(), "role:coder".to_owned()),
        ]
    );
    assert_eq!(fs::read_to_string(dir.join("CONFIG.md")).unwrap(), CONFIG);
    assert_eq!(fs::read_to_string(dir.join("GENESIS.md")).unwrap(), GENESIS);
    assert_eq!(
        fs::read_to_string(dir.join("roles/coder.md")).unwrap(),
        CODER
    );
    assert_eq!(
        fs::read_to_string(dir.join("merge-gate/gate.toml")).unwrap(),
        GATE
    );
    let version = json(&repo.nxs(&["factory", "show", "config"]))["version"].clone();
    assert_eq!(json(&out)["files"][0]["version"], version);
}

#[test]
fn export_replaces_a_file_already_there_leaves_the_rest_and_skips_a_retired_role() {
    let repo = Repo::new("factory-export-again");
    repo.write("config", CONFIG);
    let dir = repo.base.join("exported");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("CONFIG.md"), "# An older config\n").unwrap();
    fs::write(dir.join("notes.txt"), "kept\n").unwrap();

    let role = repo.base.join("old.md");
    fs::write(&role, CODER.replace("coder", "old")).unwrap();
    let edited = repo.nxs(&[
        "factory",
        "edit",
        "role:old",
        "--file",
        role.to_str().unwrap(),
        "--why",
        "A role to retire",
    ]);
    assert_eq!(edited.code, 0, "{}", stdout(&edited));
    let proposed = repo.nxs(&["factory", "propose", "retire-role:old", "--why", "Retired"]);
    assert_eq!(proposed.code, 0, "{}", stdout(&proposed));
    let key = json(&proposed)["key"].as_str().unwrap().to_owned();
    let retired = repo.nxs(&["factory", "accept", &key]);
    assert_eq!(retired.code, 0, "{}", stdout(&retired));

    let out = repo.nxs(&["factory", "export", dir.to_str().unwrap(), "--md"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert!(stdout(&out).contains("CONFIG.md"), "{}", stdout(&out));
    assert_eq!(fs::read_to_string(dir.join("CONFIG.md")).unwrap(), CONFIG);
    assert_eq!(fs::read_to_string(dir.join("notes.txt")).unwrap(), "kept\n");
    assert!(
        !dir.join("roles/old.md").exists(),
        "a retired role is not written"
    );
}
