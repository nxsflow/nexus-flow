//! `nxs prime`'s genesis and goals parts (RFC 0003, "`nxs prime`", "The genesis", "The goals";
//! NXS-348): the role file's `prime` block chooses each with `full`, `pointer` or `none`. In JSON
//! `genesis` and `goals` follow the role block and precede `tickets`; `full` prints the file's
//! text unchanged, or `text: null` when the file is missing, which is not an error; `pointer`
//! names the file; `none`, or no key, prints no part. Until `nxs goal list` exists the goals part
//! prints `factory/GOALS.md`, with `source: "goals_md"`. In Markdown each part stands under an H1,
//! between "# Role" and the tickets part. An invalid value makes the whole block invalid.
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

/// `text` as a JSON string.
fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap()
}

#[test]
fn full_and_pointer_print_the_parts_after_the_role_block_and_none_prints_none() {
    let space = Space::new("prime-genesis-json");
    let coder = space.coder(None);
    factory_file(&space, "GENESIS.md", Some(GENESIS));
    factory_file(&space, "GOALS.md", Some(GOALS));

    coder_file(&space, "  genesis: full\n  goals: full\n  tickets: own\n");
    let full = space.read(Some(&coder), &["prime"]);
    coder_file(&space, "  genesis: pointer\n  goals: pointer\n");
    let pointer = space.read(Some(&coder), &["prime"]);
    coder_file(
        &space,
        "  genesis: none\n  goals: none\n  topics: [sessions]\n",
    );
    let none = space.read(Some(&coder), &["prime"]);
    coder_file(&space, "  topics: [sessions]\n");
    let without = space.read(Some(&coder), &["prime"]);

    let genesis_full = format!(
        "{{\"mode\":\"full\",\"path\":\"factory/GENESIS.md\",\"text\":{}}}",
        quoted(GENESIS)
    );
    let goals_full = format!(
        "{{\"mode\":\"full\",\"source\":\"goals_md\",\"path\":\"factory/GOALS.md\",\"text\":{}}}",
        quoted(GOALS)
    );
    assert!(
        full.contains(&format!(
            "\"ticket_key\":null,\"genesis\":{genesis_full},\"goals\":{goals_full},\"tickets\":{{\"kind\":\"own\""
        )),
        "genesis and goals after the role block, before tickets: {full}"
    );
    assert!(
        pointer.contains(
            "\"ticket_key\":null,\"genesis\":{\"mode\":\"pointer\",\"path\":\"factory/GENESIS.md\"},\
             \"goals\":{\"mode\":\"pointer\",\"source\":\"goals_md\",\"path\":\"factory/GOALS.md\"},\
             \"decisions\":"
        ),
        "a pointer names the file and holds no text: {pointer}"
    );
    assert_eq!(none, without, "none prints what no key prints");
    let none: Value = serde_json::from_str(&none).unwrap();
    assert!(none.get("genesis").is_none(), "{none}");
    assert!(none.get("goals").is_none(), "{none}");
}

#[test]
fn a_missing_file_prints_text_null_and_is_not_an_error() {
    let space = Space::new("prime-genesis-missing");
    let coder = space.coder(None);
    factory_file(&space, "GENESIS.md", None);
    factory_file(&space, "GOALS.md", None);
    coder_file(&space, "  genesis: full\n  goals: full\n");

    let text = space.read(Some(&coder), &["prime"]);
    let md = space.read(Some(&coder), &["prime", "--md"]);

    assert!(
        text.contains(
            "\"ticket_key\":null,\"genesis\":{\"mode\":\"full\",\"path\":\"factory/GENESIS.md\",\"text\":null},\
             \"goals\":{\"mode\":\"full\",\"source\":\"goals_md\",\"path\":\"factory/GOALS.md\",\"text\":null},\
             \"decisions\":"
        ),
        "{text}"
    );
    assert!(!text.contains("role_file_error"), "{text}");
    assert_eq!(
        without_usage(&md)
            .split("# Decisions in force\n")
            .next()
            .unwrap(),
        "# Role\n\n- role: coder\n- role_file: factory/roles/coder.md\n\n\
         # Genesis\n\n`factory/GENESIS.md` is not in the working tree.\n\n\
         # Goals in focus\n\n`factory/GOALS.md` is not in the working tree.\n\n",
        "{md}"
    );
}

#[test]
fn markdown_prints_each_part_under_its_heading_between_the_role_and_the_tickets() {
    let space = Space::new("prime-genesis-md");
    let coder = space.coder(None);
    factory_file(&space, "GENESIS.md", Some(GENESIS));
    factory_file(&space, "GOALS.md", Some(GOALS));

    coder_file(&space, "  genesis: full\n  goals: full\n  tickets: own\n");
    let full = space.read(Some(&coder), &["prime", "--md"]);
    coder_file(&space, "  genesis: pointer\n  goals: pointer\n");
    let pointer = space.read(Some(&coder), &["prime", "--md"]);

    assert_eq!(
        without_usage(&full)
            .split("# Your ticket\n")
            .next()
            .unwrap(),
        format!(
            "# Role\n\n- role: coder\n- role_file: factory/roles/coder.md\n\n\
             # Genesis\n\n{GENESIS}\n# Goals in focus\n\n{GOALS}\n"
        ),
        "{full}"
    );
    assert_eq!(
        without_usage(&pointer)
            .split("# Decisions in force\n")
            .next()
            .unwrap(),
        "# Role\n\n- role: coder\n- role_file: factory/roles/coder.md\n\n\
         # Genesis\n\nRead `factory/GENESIS.md`.\n\n\
         # Goals in focus\n\nRead `factory/GOALS.md`.\n\n",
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
        "  genesis: full\n  goals: all\n  topics: [sessions]\n",
    );
    let invalid = space.read(Some(&coder), &["prime"]);
    space.role_file("coder", "# Role: coder\n");
    let no_block = space.read(Some(&coder), &["prime"]);

    let value: Value = serde_json::from_str(&invalid).unwrap();
    assert_eq!(
        value["role_file_error"]["code"], "invalid_prime_block",
        "{invalid}"
    );
    assert!(
        value["role_file_error"]["message"]
            .as_str()
            .unwrap()
            .contains("prime.goals"),
        "{invalid}"
    );
    assert!(value.get("genesis").is_none(), "no part: {invalid}");
    assert!(value.get("decision_topics").is_none(), "{invalid}");
    assert_eq!(
        decisions_part(&invalid),
        decisions_part(&no_block),
        "every decision in force, as with no block"
    );
}
