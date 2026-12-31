//! `nxs prime`'s genesis and goals parts read from the files (RFC 0003, "`nxs prime`", "The
//! genesis", "The goals"; NXS-348; RFC 0013, "`nxs prime`"): the role's `prime` block chooses
//! each with `full`, `outline`, `pointer` or `none`; a missing key is `full` for GENESIS and
//! `outline` for the goals (`prime_budget.rs` holds what an outline prints). In JSON each part is `{mode, source: "files", path, version?, text?}` and
//! stands after FACTORY and CONFIG and before `tickets`; `full` prints the file's text unchanged,
//! or `text: null` when the file is missing, which is not an error; `pointer` names the file;
//! `none` prints no part. In Markdown each part stands under an H1, "# Genesis" or "# Goals". An
//! invalid value makes the whole block invalid, and the defaults apply.
//!
//! Linux only, as `prime_role.rs`, whose fixture it shares. The role file and the factory's files
//! are rewritten in the working tree between reads, since `nxs prime` reads them at every run.

#![cfg(target_os = "linux")]

mod common;
mod prime_space;

use std::fs;

use prime_space::{decisions_part, without_usage, Space};
use serde_json::Value;

const GENESIS: &str = "# GENESIS.md — the product\n\nWhat we build, \"quoted\".\n";
const GOALS: &str = "# GOALS.md — the owner's goals\n\n## G1 · The first goal\n";

/// Writes `factory/<name>` in the working tree, or removes it with `None`.
fn factory_file(space: &Space, name: &str, text: Option<&str>) {
    let path = space.base.join("repo/factory").join(name);
    match text {
        Some(text) => fs::write(path, text).unwrap(),
        None => {
            let _ = fs::remove_file(path);
        }
    }
}

/// The role file of a coder whose `prime` block holds `keys`.
fn coder_file(space: &Space, keys: &str) {
    space.role_file(
        "coder",
        &format!("---\nprime:\n{keys}---\n\n# Role: coder\n"),
    );
}

/// The index of `key` among the top-level keys of a line of JSON.
fn at(text: &str, key: &str) -> usize {
    text.find(&format!("\"{key}\":{{"))
        .unwrap_or_else(|| panic!("{key} in {text}"))
}

#[test]
fn full_and_pointer_print_the_parts_after_config_and_none_prints_none() {
    let space = Space::new("prime-genesis-json");
    let coder = space.coder(None);
    factory_file(&space, "GENESIS.md", Some(GENESIS));
    factory_file(&space, "GOALS.md", Some(GOALS));

    coder_file(&space, "  genesis: full\n  goals: full\n  tickets: own\n");
    let full_text = space.read(Some(&coder), &["prime"]);
    coder_file(&space, "  genesis: pointer\n  goals: pointer\n");
    let pointer = space.ok(Some(&coder), &["prime"]);
    coder_file(
        &space,
        "  genesis: none\n  goals: none\n  topics: [sessions]\n",
    );
    let none = space.ok(Some(&coder), &["prime"]);
    coder_file(&space, "  topics: [sessions]\n");
    let without = space.ok(Some(&coder), &["prime"]);

    let full: Value = serde_json::from_str(&full_text).unwrap();
    assert_eq!(full["genesis"]["mode"], "full");
    assert_eq!(full["genesis"]["source"], "files");
    assert_eq!(full["genesis"]["path"], "factory/GENESIS.md");
    assert_eq!(full["genesis"]["text"], GENESIS);
    assert!(full["genesis"]["version"].is_string(), "{full}");
    assert_eq!(full["goals"]["mode"], "full");
    assert_eq!(full["goals"]["source"], "files");
    assert_eq!(full["goals"]["path"], "factory/GOALS.md");
    assert_eq!(full["goals"]["text"], GOALS);
    assert!(
        at(&full_text, "config") < at(&full_text, "genesis")
            && at(&full_text, "genesis") < at(&full_text, "goals")
            && at(&full_text, "goals") < at(&full_text, "tickets"),
        "genesis and goals after config, before tickets: {full_text}"
    );
    for part in ["genesis", "goals"] {
        assert_eq!(pointer[part]["mode"], "pointer", "{pointer}");
        assert!(pointer[part].get("text").is_none(), "no text: {pointer}");
    }
    assert_eq!(pointer["goals"]["path"], "factory/GOALS.md");
    assert!(none.get("genesis").is_none(), "{none}");
    assert!(none.get("goals").is_none(), "{none}");
    assert_eq!(without["genesis"]["mode"], "full", "the default: {without}");
    assert_eq!(without["genesis"]["text"], GENESIS);
    assert_eq!(
        without["goals"]["mode"], "outline",
        "the default: {without}"
    );
    assert_eq!(
        without["goals"]["text"],
        "- GOALS.md — the owner's goals\n  - G1 · The first goal\n\nRead `factory/GOALS.md` for the full text.\n"
    );
}

#[test]
fn a_missing_file_prints_text_null_and_is_not_an_error() {
    let space = Space::new("prime-genesis-missing");
    let coder = space.coder(None);
    factory_file(&space, "GENESIS.md", None);
    factory_file(&space, "GOALS.md", None);
    coder_file(&space, "  genesis: full\n  goals: full\n");

    let json = space.ok(Some(&coder), &["prime"]);
    let md = space.read(Some(&coder), &["prime", "--md"]);

    for part in ["genesis", "goals"] {
        assert_eq!(json[part]["mode"], "full", "{json}");
        assert_eq!(json[part]["text"], Value::Null, "{json}");
        assert!(json[part].get("version").is_none(), "{json}");
    }
    assert!(json.get("role_error").is_none(), "{json}");
    assert_eq!(
        without_usage(&md)
            .split("# Decisions in force\n")
            .next()
            .unwrap(),
        "# Role\n\n- role: coder\n- role_source: files\n\n# Role: coder\n\n\
         # Factory\n\n`factory/FACTORY.md` is not in the working tree.\n\n\
         # Config\n\n`factory/CONFIG.md` is not in the working tree.\n\n\
         # Genesis\n\n`factory/GENESIS.md` is not in the working tree.\n\n\
         # Goals\n\n`factory/GOALS.md` is not in the working tree.\n\n",
        "{md}"
    );
}

#[test]
fn markdown_prints_each_part_under_its_heading_between_config_and_the_tickets() {
    let space = Space::new("prime-genesis-md");
    let coder = space.coder(None);
    factory_file(&space, "GENESIS.md", Some(GENESIS));
    factory_file(&space, "GOALS.md", Some(GOALS));

    coder_file(&space, "  genesis: full\n  goals: full\n  tickets: own\n");
    let full = space.read(Some(&coder), &["prime", "--md"]);
    coder_file(&space, "  genesis: pointer\n  goals: pointer\n");
    let pointer = space.read(Some(&coder), &["prime", "--md"]);

    let after_config = |md: &str, end: &str| -> String {
        let rest = without_usage(md);
        let start = rest.find("# Genesis\n").expect("a genesis part");
        rest[start..].split(end).next().unwrap().to_owned()
    };
    assert_eq!(
        after_config(&full, "# Your ticket\n"),
        format!("# Genesis\n\n{GENESIS}\n# Goals\n\n{GOALS}\n"),
        "{full}"
    );
    assert!(
        without_usage(&full).find("# Config\n") < without_usage(&full).find("# Genesis\n"),
        "{full}"
    );
    assert_eq!(
        after_config(&pointer, "# Decisions in force\n"),
        "# Genesis\n\nRead `factory/GENESIS.md`.\n\n\
         # Goals\n\nRead `factory/GOALS.md`.\n\n",
        "{pointer}"
    );
}

#[test]
fn an_invalid_value_makes_the_whole_block_invalid() {
    let space = Space::new("prime-genesis-invalid");
    let coder = space.coder(None);
    factory_file(&space, "GENESIS.md", Some(GENESIS));
    coder_file(
        &space,
        "  genesis: pointer\n  goals: all\n  topics: [sessions]\n",
    );
    let invalid = space.read(Some(&coder), &["prime"]);
    space.role_file("coder", "# Role: coder\n");
    let no_block = space.read(Some(&coder), &["prime"]);

    let value: Value = serde_json::from_str(&invalid).unwrap();
    assert_eq!(
        value["role_error"]["code"], "invalid_prime_block",
        "{invalid}"
    );
    assert!(
        value["role_error"]["message"]
            .as_str()
            .unwrap()
            .contains("prime.goals"),
        "{invalid}"
    );
    assert_eq!(
        value["genesis"]["mode"], "full",
        "the defaults, not the block's pointer: {invalid}"
    );
    assert!(value.get("decision_topics").is_none(), "{invalid}");
    assert_eq!(
        decisions_part(&invalid),
        decisions_part(&no_block),
        "every decision in force, as with no block"
    );
}
