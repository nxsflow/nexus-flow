//! The role file's `prime` block (RFC 0003, "`nxs prime`", "The role file's `prime` block", "An
//! invalid block does not stop `nxs prime`"): where the block is, what it holds, and each case
//! that makes it invalid, which gives `invalid_prime_block` with a message naming the file and
//! the key; a missing role file gives `role_file_missing`.

use std::fs;

use crate::members::prime_block::{
    parse, read, PrimeBlock, PrimeMode, PrimeTickets, RoleError, RoleErrorCode,
};

const FILE: &str = "factory/roles/coder.md";

fn block(front: &str) -> String {
    format!("---\n{front}---\n\n# Role: coding agent\n")
}

fn ok(text: &str) -> Option<PrimeBlock> {
    parse(FILE, text).unwrap_or_else(|e| panic!("a valid block: {e:?}"))
}

/// The error of an invalid block, checked to be `invalid_prime_block` and to name the file.
fn invalid(front: &str) -> RoleError {
    let error = parse(FILE, &block(front)).expect_err("an invalid block");
    assert_eq!(error.code, RoleErrorCode::InvalidPrimeBlock, "{error:?}");
    assert!(error.message.contains(FILE), "names the file: {error:?}");
    error
}

fn topics(list: &[&str]) -> Vec<String> {
    list.iter().map(|t| (*t).to_owned()).collect()
}

#[test]
fn the_rfcs_example_block_is_read() {
    let text = block("prime:\n  tickets: own\n  topics: [tickets, rfc, review]\n");

    assert_eq!(
        ok(&text),
        Some(PrimeBlock {
            tickets: Some(PrimeTickets::Own),
            topics: topics(&["tickets", "rfc", "review"]),
            ..PrimeBlock::default()
        })
    );
}

#[test]
fn next_takes_its_limit_and_is_seven_without_one() {
    assert_eq!(
        ok(&block("prime:\n  tickets: next\n  limit: 12\n")),
        Some(PrimeBlock {
            tickets: Some(PrimeTickets::Next { limit: 12 }),
            topics: Vec::new(),
            ..PrimeBlock::default()
        })
    );
    assert_eq!(
        ok(&block("prime:\n  tickets: next\n")),
        Some(PrimeBlock {
            tickets: Some(PrimeTickets::Next { limit: 7 }),
            topics: Vec::new(),
            ..PrimeBlock::default()
        })
    );
    assert_eq!(
        ok(&block("prime:\n  tickets: next\n  limit: 1\n")).and_then(|b| b.tickets),
        Some(PrimeTickets::Next { limit: 1 })
    );
    assert_eq!(
        ok(&block("prime:\n  tickets: next\n  limit: 100\n")).and_then(|b| b.tickets),
        Some(PrimeTickets::Next { limit: 100 })
    );
}

#[test]
fn every_key_is_optional_and_other_keys_than_prime_are_the_teams() {
    let text = block(
        "name: coder\ndescription: writes the code\nprime:\n  topics:\n    - review\n    - rfc\n",
    );

    assert_eq!(
        ok(&text),
        Some(PrimeBlock {
            tickets: None,
            topics: topics(&["review", "rfc"]),
            ..PrimeBlock::default()
        })
    );
    assert_eq!(ok(&block("prime: {}\n")), Some(PrimeBlock::default()));
}

#[test]
fn a_file_without_a_block_or_without_prime_has_no_block() {
    assert_eq!(ok("# Role: coding agent\n\nNo front matter.\n"), None);
    assert_eq!(ok(""), None);
    assert_eq!(
        ok("# Role\n\n---\n\nprime:\n  tickets: own\n---\n"),
        None,
        "a --- further down is a Markdown rule"
    );
    assert_eq!(
        ok(" ---\nprime:\n  tickets: own\n---\n"),
        None,
        "the first line is exactly ---"
    );
    assert_eq!(ok(&block("name: coder\n")), None);
    assert_eq!(ok(&block("")), None, "an empty block holds no prime");
}

#[test]
fn a_block_that_is_not_valid_yaml_is_invalid() {
    invalid("prime: [tickets\n");
    invalid("prime:\n  tickets: own\n  tickets: next\n");
}

#[test]
fn a_block_that_is_not_a_mapping_is_invalid() {
    invalid("- prime\n- tickets\n");
}

#[test]
fn a_block_that_never_ends_is_invalid() {
    let error = parse(FILE, "---\nprime:\n  tickets: own\n").expect_err("no closing ---");
    assert_eq!(error.code, RoleErrorCode::InvalidPrimeBlock);
    assert!(error.message.contains(FILE), "{error:?}");
}

#[test]
fn a_prime_that_is_not_a_mapping_is_invalid() {
    let error = invalid("prime: own\n");
    assert!(error.message.contains("prime"), "{error:?}");
    invalid("prime:\n");
    invalid("prime: [tickets, own]\n");
}

#[test]
fn an_unknown_key_under_prime_is_invalid() {
    let error = invalid("prime:\n  topic: [review]\n");
    assert!(
        error.message.contains("prime.topic"),
        "names the key: {error:?}"
    );
}

#[test]
fn tickets_other_than_next_or_own_is_invalid() {
    let error = invalid("prime:\n  tickets: all\n");
    assert!(error.message.contains("prime.tickets"), "{error:?}");
    invalid("prime:\n  tickets: Own\n");
    invalid("prime:\n  tickets: 7\n");
    invalid("prime:\n  tickets:\n");
}

#[test]
fn a_limit_out_of_range_or_not_a_whole_number_is_invalid() {
    for limit in ["0", "101", "-1", "7.5", "\"7\"", "seven", ""] {
        let error = invalid(&format!("prime:\n  tickets: next\n  limit: {limit}\n"));
        assert!(error.message.contains("prime.limit"), "{limit}: {error:?}");
    }
}

#[test]
fn a_limit_with_own_or_without_tickets_is_invalid() {
    let error = invalid("prime:\n  tickets: own\n  limit: 5\n");
    assert!(error.message.contains("prime.limit"), "{error:?}");
    invalid("prime:\n  limit: 5\n");
}

#[test]
fn a_topic_that_is_not_a_lowercase_tag_is_invalid() {
    let error = invalid("prime:\n  topics: [review, Review]\n");
    assert!(error.message.contains("prime.topics"), "{error:?}");
    assert!(
        error.message.contains("Review"),
        "names the topic: {error:?}"
    );
    invalid("prime:\n  topics: [two words]\n");
    invalid("prime:\n  topics: [-review]\n");
    invalid("prime:\n  topics: [7]\n");
    invalid("prime:\n  topics: review\n");
    invalid("prime:\n  topics: []\n");
}

#[test]
fn a_missing_role_file_is_role_file_missing_and_a_present_one_is_read() {
    let root = std::env::temp_dir().join(format!("nxs-prime-block-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("factory/roles")).unwrap();

    let missing = read(&root, FILE).expect_err("no file");
    fs::write(root.join(FILE), block("prime:\n  tickets: own\n")).unwrap();
    let present = read(&root, FILE);
    fs::remove_dir_all(&root).unwrap();

    assert_eq!(missing.code, RoleErrorCode::RoleMissing);
    assert!(missing.message.contains(FILE), "{missing:?}");
    assert_eq!(
        present,
        Ok(Some(PrimeBlock {
            tickets: Some(PrimeTickets::Own),
            topics: Vec::new(),
            ..PrimeBlock::default()
        }))
    );
}

#[test]
fn the_codes_print_as_the_rfc_names_them() {
    assert_eq!(RoleErrorCode::RoleMissing.as_str(), "role_missing");
    assert_eq!(
        RoleErrorCode::InvalidPrimeBlock.as_str(),
        "invalid_prime_block"
    );
}

#[test]
fn a_block_with_crlf_line_endings_is_read() {
    assert_eq!(
        ok("---\r\nprime:\r\n  tickets: own\r\n---\r\n# Role\r\n"),
        Some(PrimeBlock {
            tickets: Some(PrimeTickets::Own),
            topics: Vec::new(),
            ..PrimeBlock::default()
        })
    );
}

#[test]
fn the_text_parts_take_full_outline_pointer_or_none() {
    assert_eq!(
        ok(&block(
            "prime:\n  genesis: full\n  goals: pointer\n  tickets: next\n"
        )),
        Some(PrimeBlock {
            tickets: Some(PrimeTickets::Next { limit: 7 }),
            topics: Vec::new(),
            factory: Some(PrimeMode::Full),
            config: Some(PrimeMode::Full),
            genesis: Some(PrimeMode::Full),
            goals: Some(PrimeMode::Pointer),
            budget: None,
        })
    );
    assert_eq!(
        ok(&block(
            "prime:\n  factory: pointer\n  config: none\n  genesis: pointer\n  goals: outline\n"
        )),
        Some(PrimeBlock {
            factory: Some(PrimeMode::Pointer),
            config: None,
            genesis: Some(PrimeMode::Pointer),
            goals: Some(PrimeMode::Outline),
            ..PrimeBlock::default()
        })
    );
    assert_eq!(
        ok(&block("prime:\n  genesis: none\n  goals: none\n")),
        Some(PrimeBlock {
            genesis: None,
            goals: None,
            ..PrimeBlock::default()
        }),
        "none prints no part"
    );
}

#[test]
fn a_missing_key_takes_the_default_full_and_the_goals_outline() {
    let defaults = PrimeBlock::default();
    assert_eq!(defaults.factory, Some(PrimeMode::Full));
    assert_eq!(defaults.config, Some(PrimeMode::Full));
    assert_eq!(defaults.genesis, Some(PrimeMode::Full));
    assert_eq!(defaults.goals, Some(PrimeMode::Outline));
    assert_eq!(defaults.tickets, None);
    assert_eq!(
        ok(&block("prime:\n  topics: [review]\n")).unwrap().genesis,
        Some(PrimeMode::Full)
    );
}

#[test]
fn a_text_part_other_than_its_modes_is_invalid() {
    for key in ["factory", "config", "genesis", "goals"] {
        for value in ["all", "Full", "true", "7", "[full]", ""] {
            let error = invalid(&format!("prime:\n  {key}: {value}\n"));
            assert!(
                error.message.contains(&format!("prime.{key}")),
                "{key}: {value}: {error:?}"
            );
            assert!(
                error.message.contains("full, outline, pointer or none"),
                "says what it takes: {key}: {value}: {error:?}"
            );
        }
    }
    assert_eq!(
        ok(&block("prime:\n  genesis: outline\n")).unwrap().genesis,
        Some(PrimeMode::Outline)
    );
    let error = invalid("prime:\n  genesis: full\n  goals: everything\n  tickets: own\n");
    assert!(error.message.contains("prime.goals"), "{error:?}");
}

#[test]
fn budget_takes_a_whole_number_of_kib_from_16_to_512() {
    assert_eq!(
        ok(&block("prime:\n  budget: 16\n")).unwrap().budget,
        Some(16)
    );
    assert_eq!(
        ok(&block("prime:\n  budget: 512\n")).unwrap().budget,
        Some(512)
    );
    assert_eq!(PrimeBlock::default().budget, None);
    for value in ["8", "513", "64.5", "big", "[64]", "-1"] {
        let error = invalid(&format!("prime:\n  budget: {value}\n"));
        assert!(
            error.message.contains("prime.budget")
                && error.message.contains("whole number of KiB from 16 to 512"),
            "{value}: {error:?}"
        );
    }
}
