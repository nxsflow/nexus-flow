//! `nxs prime`'s outlines and budget (RFC 0013, "`nxs prime`", "Modes", "The budget"; NXS-638).
//!
//! `outline` prints a text's headings of levels 1 to 3, each with the first sentence of the
//! paragraph under it, then a line naming where the full text is. The same text always gives the
//! same outline.
//!
//! `nxs prime` prints within a budget: 64 KiB of Markdown by default, or the role's `prime` block's
//! `budget` in KiB, from 16 to 512. When the parts exceed it, it lowers them one step at a time:
//! the decisions to those of the role's topics, or without topics to the newest that fit; the
//! goals from `full` to `outline`; GENESIS from `full` to `outline`, then to `pointer`; the
//! tickets to their first three. The usage, the role, FACTORY and CONFIG are never lowered, and
//! when they alone exceed the budget, `nxs prime` prints them anyway and says so. JSON carries
//! `budget: {limit, used, fits, lowered: [{part, from, to}]}`, and Markdown lists every step under
//! "# Budget". The decisions are cut first, to the newest that fit beside the other parts, and
//! fill what a later step frees; a cut that ends with every decision printed is not listed.
//!
//! Linux only, as `prime_role.rs`, whose fixture it shares: every member reads the files there.

#![cfg(target_os = "linux")]

mod common;
mod prime_space;

use std::fs;

use prime_space::Space;
use serde_json::{json, Value};

/// Writes `factory/<name>` in the working tree.
fn file(space: &Space, name: &str, text: &str) {
    fs::write(space.base.join("repo/factory").join(name), text).unwrap();
}

/// The coder's role file, with `keys` in its `prime` block.
fn coder_block(space: &Space, keys: &str) {
    space.role_file(
        "coder",
        &format!("---\nprime:\n{keys}---\n\n# Role: coder\n"),
    );
}

/// A GENESIS of `sections` sections of about 1 KiB each, every one under an H2 with a first
/// sentence.
fn long_genesis(sections: usize) -> String {
    let mut text = String::from("# GENESIS\n\nWhat we build. More of it.\n");
    for n in 0..sections {
        text.push_str(&format!(
            "\n## Section {n}\n\nSection {n} says one thing. {}\n",
            "It goes on for a while. ".repeat(40)
        ));
    }
    text
}

const OUTLINED: &str = "# GENESIS.md — the product\n\nWe build a tool. It helps.\n\n\
    ## Principles\n\nOne rule first! More rules.\n\n\
    ### Deep\n\nText here\nwrapped on a line.\n\n\
    #### Too deep\n\nNot in the outline.\n\n\
    ## Empty\n\n\
    ## Last\n\n- an item, not a paragraph.\n";

#[test]
fn outline_prints_the_headings_to_level_three_with_their_first_sentence() {
    let space = Space::new("prime-budget-outline");
    let coder = space.coder(None);
    file(&space, "GENESIS.md", OUTLINED);
    coder_block(&space, "  genesis: outline\n");

    let json = space.ok(Some(&coder), &["prime"]);
    let md = space.read(Some(&coder), &["prime", "--md"]);
    let again = space.ok(Some(&coder), &["prime"]);

    let outline = "- GENESIS.md — the product: We build a tool.\n\
                   \x20 - Principles: One rule first!\n\
                   \x20   - Deep: Text here wrapped on a line.\n\
                   \x20 - Empty\n\
                   \x20 - Last\n\
                   \n\
                   Read `factory/GENESIS.md` for the full text.\n";
    assert_eq!(json["genesis"]["mode"], "outline", "{json}");
    assert_eq!(json["genesis"]["text"], outline);
    assert!(json["genesis"]["version"].is_string(), "{json}");
    assert!(md.contains(&format!("# Genesis\n\n{outline}")), "{md}");
    assert_eq!(
        json["genesis"], again["genesis"],
        "the same text, the same outline"
    );
}

#[test]
fn the_default_budget_is_64_kib_and_a_small_prime_lowers_nothing() {
    let space = Space::new("prime-budget-default");
    let coder = space.coder(None);
    file(&space, "GENESIS.md", OUTLINED);
    coder_block(&space, "  goals: none\n");

    let json = space.ok(Some(&coder), &["prime"]);
    let md = space.read(Some(&coder), &["prime", "--md"]);

    assert_eq!(json["budget"]["limit"], 65536, "{json}");
    assert_eq!(json["budget"]["fits"], true);
    assert_eq!(json["budget"]["lowered"], json!([]));
    let used = json["budget"]["used"].as_u64().unwrap();
    assert_eq!(used, md.len() as u64, "used counts the Markdown's bytes");
    assert!(!md.contains("# Budget"), "nothing to report: {md}");
}

#[test]
fn over_the_budget_genesis_is_outlined_and_the_decisions_that_fit_stay() {
    let space = Space::new("prime-budget-lowered");
    let coder = space.coder(None);
    space.decision("A second rule", "review");
    file(&space, "GENESIS.md", &long_genesis(30));
    coder_block(&space, "  budget: 16\n  goals: none\n");

    let json = space.ok(Some(&coder), &["prime"]);
    let md = space.read(Some(&coder), &["prime", "--md"]);

    assert_eq!(json["budget"]["limit"], 16384, "{json}");
    assert_eq!(json["budget"]["fits"], true, "{json}");
    assert_eq!(
        json["budget"]["lowered"],
        json!([{"part": "genesis", "from": "full", "to": "outline"}]),
        "the decisions were cut first, and all fit again once GENESIS is outlined: {json}"
    );
    assert_eq!(json["genesis"]["mode"], "outline");
    assert!(json["budget"]["used"].as_u64().unwrap() <= 16384);
    assert_eq!(
        json["budget"]["used"].as_u64().unwrap(),
        md.len() as u64,
        "{md}"
    );
    let decisions = json["decisions"].as_array().unwrap();
    assert_eq!(
        decisions.len(),
        2,
        "both fit once GENESIS is outlined: {json}"
    );
    assert!(md.contains("# Budget\n"), "{md}");
    assert!(
        md.contains("- genesis: full → outline; `factory/GENESIS.md` holds the full text."),
        "{md}"
    );
}

#[test]
fn the_rules_are_never_lowered_and_prime_says_when_they_alone_exceed_it() {
    let space = Space::new("prime-budget-over");
    let coder = space.coder(None);
    file(
        &space,
        "FACTORY.md",
        &long_genesis(20).replace("GENESIS", "FACTORY"),
    );
    file(&space, "GENESIS.md", OUTLINED);
    coder_block(&space, "  budget: 16\n  goals: none\n");

    let json = space.ok(Some(&coder), &["prime"]);
    let md = space.read(Some(&coder), &["prime", "--md"]);

    assert_eq!(json["factory"]["mode"], "full", "never lowered: {json}");
    assert_eq!(json["budget"]["fits"], false, "{json}");
    assert_eq!(
        json["genesis"]["mode"], "pointer",
        "lowered as far as it goes"
    );
    let lowered: Vec<&Value> = json["budget"]["lowered"]
        .as_array()
        .unwrap()
        .iter()
        .collect();
    assert!(
        lowered.contains(&&json!({"part": "genesis", "from": "outline", "to": "pointer"})),
        "{json}"
    );
    assert!(json["budget"]["used"].as_u64().unwrap() > 16384);
    assert!(
        md.contains("The usage, the role, FACTORY and CONFIG alone exceed the budget of 16 KiB"),
        "{md}"
    );
}

#[test]
fn a_budget_outside_16_to_512_makes_the_block_invalid() {
    let space = Space::new("prime-budget-invalid");
    let coder = space.coder(None);
    coder_block(&space, "  budget: 8\n");

    let json = space.ok(Some(&coder), &["prime"]);

    assert_eq!(json["role_error"]["code"], "invalid_prime_block", "{json}");
    assert!(
        json["role_error"]["message"]
            .as_str()
            .unwrap()
            .contains("prime.budget"),
        "{json}"
    );
    assert_eq!(json["budget"]["limit"], 65536, "the default");
}
