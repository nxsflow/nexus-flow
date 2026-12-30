//! `nxs prime` reads the factory space (RFC 0013, "`nxs prime`"; NXS-638). pm, a reader of the
//! repository's factory space, reads its role, FACTORY, CONFIG and GENESIS there once the space
//! holds a FACTORY, and the goals from the goal records, each part with `source:
//! "factory_space"`. A repository whose factory space holds no FACTORY reads the files of the
//! working tree as before, with `source: "files"`. A role session, which is no member of the
//! factory space and has no copy to read yet, reads the files too. A part whose text exists in
//! neither says so, and `nxs prime` still succeeds. Rich text keeps a table's cells, not the
//! padding a file may give its columns, so a padded table reads unpadded from the space.
//!
//! Linux only, as `prime_role.rs`, whose fixture it shares.

#![cfg(target_os = "linux")]

mod common;
mod prime_space;

use std::fs;
use std::path::{Path, PathBuf};

use common::{nxs, stdout};
use prime_space::Space;
use serde_json::Value;

/// This repository's own factory, as files.
fn ours(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../factory")
        .join(name)
}

/// Runs `nxs <args>` on the device in the test repository; it must succeed.
fn device(space: &Space, args: &[&str]) -> Value {
    let out = nxs(&space.base, &space.base.join("repo"), args);
    assert_eq!(out.code, 0, "device nxs {args:?}: {}", stdout(&out));
    serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}: {}", stdout(&out)))
}

/// The device installs the shipped defaults into the factory space, and the device and pm sync.
fn install(space: &Space) {
    device(space, &["factory", "install"]);
    device(space, &["sync", "--timeout", "30"]);
    space.ok(Some(&space.pm), &["sync", "--timeout", "30"]);
}

/// Writes `factory/<name>` in the test repository's working tree, or removes it with `None`.
fn file(space: &Space, name: &str, text: Option<&str>) {
    let path = space.base.join("repo/factory").join(name);
    match text {
        Some(text) => {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap()
        }
        None => {
            let _ = fs::remove_file(path);
        }
    }
}

/// The text the factory space holds for `target`, as `nxs factory show` prints it.
fn shown(space: &Space, target: &str) -> String {
    let shown = space.ok(Some(&space.pm), &["factory", "show", target]);
    shown["markdown"].as_str().unwrap().to_owned()
}

/// `markdown` with its tables' cells unpadded, as rich text holds a table: `| a | b |`, and
/// `| --- | --- |` under the header. A file may pad the columns to line up; the space keeps the
/// cells, not the padding.
fn unpadded(markdown: &str) -> String {
    markdown
        .split_inclusive('\n')
        .map(|line| {
            let row = line.trim_end_matches('\n');
            if !(row.starts_with('|') && row.ends_with('|') && row.len() > 1) {
                return line.to_owned();
            }
            let cells: Vec<&str> = row[1..row.len() - 1].split('|').map(str::trim).collect();
            let rule = cells
                .iter()
                .all(|c| !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':'));
            let cells: Vec<&str> = if rule {
                cells.iter().map(|_| "---").collect()
            } else {
                cells
            };
            let end = if line.ends_with('\n') { "\n" } else { "" };
            format!("| {} |{end}", cells.join(" | "))
        })
        .collect()
}

/// The headings of a Markdown prime, H1 only, in their order.
fn headings(md: &str) -> Vec<&str> {
    md.lines()
        .filter_map(|line| line.strip_prefix("# "))
        .collect()
}

#[test]
fn pm_in_a_repository_with_an_installed_factory_reads_its_rules_from_the_factory_space() {
    let space = Space::new("prime-factory-space-pm");
    install(&space);
    let pm = Some(space.pm.as_str());

    let prime = space.ok(pm, &["prime"]);

    let modules: Vec<&str> = prime["usage"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["module"].as_str().unwrap())
        .collect();
    assert_eq!(modules, ["nxs", "factory", "goals", "tickets", "decisions"]);
    assert_eq!(prime["role"], "pm");
    assert_eq!(prime["role_source"], "factory_space");
    assert!(prime.get("role_file").is_none(), "{prime}");
    let role = space.ok(pm, &["factory", "show", "role:pm"]);
    assert_eq!(prime["role_version"], role["version"]);
    let body = prime["role_text"].as_str().unwrap();
    assert!(
        body.starts_with("# ") && role["markdown"].as_str().unwrap().ends_with(body),
        "the role's body, without its prime block: {body}"
    );
    for part in ["factory", "config"] {
        assert_eq!(prime[part]["source"], "factory_space", "{part}: {prime}");
        assert_eq!(prime[part]["mode"], "full", "{part}");
        assert_eq!(prime[part]["text"], shown(&space, part), "{part}");
        let version = space.ok(pm, &["factory", "show", part])["version"].clone();
        assert_eq!(prime[part]["version"], version, "{part}");
        assert!(prime[part].get("path").is_none(), "{part}: {prime}");
    }
    assert_eq!(prime["goals"]["source"], "factory_space", "{prime}");

    let md = space.read(pm, &["prime", "--md"]);
    let order = headings(&md);
    let at = |h: &str| {
        order
            .iter()
            .position(|o| *o == h)
            .unwrap_or_else(|| panic!("{h} in {order:?}"))
    };
    assert!(at("Using nxs") < at("Role"), "{order:?}");
    assert!(at("Role") < at("Factory"), "{order:?}");
    assert!(at("Factory") < at("Config"), "{order:?}");
    assert!(at("Config") < at("Genesis"), "{order:?}");
    assert!(at("Genesis") < at("Goals"), "{order:?}");
    assert!(at("Goals") < at("Decisions in force"), "{order:?}");
    assert!(md.contains(&shown(&space, "factory")), "{md}");
}

#[test]
fn a_repository_whose_factory_space_holds_no_factory_reads_its_files() {
    let space = Space::new("prime-factory-space-files");
    file(
        &space,
        "FACTORY.md",
        Some("# FACTORY.md\n\nThe factory, as a file.\n"),
    );
    file(
        &space,
        "CONFIG.md",
        Some("# CONFIG.md\n\nThe config, as a file.\n"),
    );
    space.role_file("pm", "# Role: pm\n\nRead the board.\n");

    let prime = space.ok(Some(&space.pm), &["prime"]);

    assert_eq!(prime["role_source"], "files", "{prime}");
    assert_eq!(prime["role_text"], "# Role: pm\n\nRead the board.\n");
    assert_eq!(prime["factory"]["source"], "files");
    assert_eq!(prime["factory"]["path"], "factory/FACTORY.md");
    assert_eq!(
        prime["factory"]["text"],
        "# FACTORY.md\n\nThe factory, as a file.\n"
    );
    assert_eq!(
        prime["config"]["text"],
        "# CONFIG.md\n\nThe config, as a file.\n"
    );
    assert_eq!(prime["goals"]["source"], "files");
}

#[test]
fn a_coder_reads_its_files_also_when_the_factory_space_holds_a_factory() {
    let space = Space::new("prime-factory-space-coder");
    install(&space);
    let coder = space.coder(None);
    file(&space, "FACTORY.md", Some("# FACTORY.md\n\nThe file.\n"));
    space.role_file("coder", "# Role: coder\n\nOne ticket.\n");

    let prime = space.ok(Some(&coder), &["prime"]);

    assert_eq!(prime["role_source"], "files", "{prime}");
    assert_eq!(prime["role_text"], "# Role: coder\n\nOne ticket.\n");
    assert_eq!(prime["factory"]["source"], "files");
    assert_eq!(prime["factory"]["text"], "# FACTORY.md\n\nThe file.\n");
    assert_eq!(prime["config"]["source"], "files");
}

#[test]
fn a_text_in_neither_place_is_reported_per_part_and_prime_succeeds() {
    let space = Space::new("prime-factory-space-missing");
    let coder = space.coder(None);
    file(&space, "FACTORY.md", None);
    file(&space, "CONFIG.md", None);
    file(&space, "GENESIS.md", None);
    file(&space, "roles/coder.md", None);

    let prime = space.ok(Some(&coder), &["prime"]);
    let md = space.read(Some(&coder), &["prime", "--md"]);

    assert_eq!(prime["role_error"]["code"], "role_missing", "{prime}");
    assert_eq!(prime["role_text"], Value::Null);
    for part in ["factory", "config", "genesis"] {
        assert_eq!(prime[part]["text"], Value::Null, "{part}: {prime}");
    }
    assert!(
        md.contains("`factory/FACTORY.md` is not in the working tree."),
        "{md}"
    );
    assert!(
        md.contains("`factory/CONFIG.md` is not in the working tree."),
        "{md}"
    );
}

#[test]
fn this_repositorys_factory_reads_the_same_from_the_space_as_from_the_files() {
    let space = Space::new("prime-factory-space-ours");
    let texts = [
        ("factory", "FACTORY.md"),
        ("config", "CONFIG.md"),
        ("genesis", "GENESIS.md"),
        ("role:pm", "roles/pm.md"),
    ];
    for (_, name) in texts {
        file(&space, name, Some(&fs::read_to_string(ours(name)).unwrap()));
    }
    let from_files = space.ok(Some(&space.pm), &["prime"]);
    for (target, name) in texts {
        let path = ours(name);
        device(
            &space,
            &[
                "factory",
                "edit",
                target,
                "--file",
                path.to_str().unwrap(),
                "--why",
                "This repository's own factory",
            ],
        );
    }
    device(&space, &["sync", "--timeout", "30"]);
    space.ok(Some(&space.pm), &["sync", "--timeout", "30"]);

    let from_space = space.ok(Some(&space.pm), &["prime"]);

    assert_eq!(from_files["factory"]["source"], "files");
    assert_eq!(from_space["factory"]["source"], "factory_space");
    for part in ["factory", "config", "genesis"] {
        let files = from_files[part]["text"].as_str().unwrap();
        let space = from_space[part]["text"].as_str().unwrap();
        assert_eq!(
            space,
            unpadded(files),
            "{part} from the space and from the files"
        );
        if space == files {
            assert_eq!(
                from_space[part]["version"], from_files[part]["version"],
                "{part}'s version"
            );
        }
    }
    assert_eq!(from_space["role_text"], from_files["role_text"]);
    assert_eq!(from_space["role_version"], from_files["role_version"]);
}
