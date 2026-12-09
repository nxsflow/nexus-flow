//! The screen of `nxs merge-gate rules` (NXS-333, G1): the commit the rules are read from, the
//! settings aligned, then each rule's id, effect and source with its text under it; rules that
//! cannot be read are a red line and the errors as a list. `-v` shows the commit in full.

use super::{Rule, RuleAt, RuleError, Rules};
use crate::output::{Render, Style};

const BASE: &str = "5ffddbd94ad7255312e7717e22fb446ec189a41f";

fn style(color: bool, verbose: bool) -> Style {
    Style {
        color,
        width: 100,
        verbose,
        now: 0,
    }
}

fn readable() -> Rules {
    Rules {
        base: BASE.to_owned(),
        readable: true,
        default: Some("owner"),
        owners: Some(vec!["cabcookie".to_owned()]),
        verdict_authors: Some(vec!["nexusflow-ug".to_owned(), "pm-bot".to_owned()]),
        rules: vec![
            Rule {
                id: "genesis.2".to_owned(),
                effect: "owner",
                source: "factory/GENESIS.md",
                text: "A change to a stored format,\n\n  - such as a new field.\n".to_owned(),
            },
            Rule {
                id: "decided-design".to_owned(),
                effect: "pm",
                source: "factory/merge-gate/gate.toml",
                text: "Only decisions the owner made.".to_owned(),
            },
        ],
        errors: Vec::new(),
    }
}

#[test]
fn readable_rules_are_the_commit_the_settings_and_each_rule_with_its_text() {
    assert_eq!(
        readable().pretty(&style(false, false)),
        "rules at 5ffddbd\n\
         \n  default          owner\
         \n  owners           cabcookie\
         \n  verdict authors  nexusflow-ug, pm-bot\n\
         \ngenesis.2       owner  factory/GENESIS.md\
         \n    A change to a stored format,\
         \n\
         \n      - such as a new field.\n\
         \ndecided-design  pm     factory/merge-gate/gate.toml\
         \n    Only decisions the owner made.\n"
    );
}

#[test]
fn the_effect_is_coloured_and_verbose_shows_the_commit_in_full() {
    let coloured = readable().pretty(&style(true, false));
    let verbose = readable().pretty(&style(false, true));

    assert!(coloured.contains("\x1b[33mowner\x1b[0m"), "{coloured:?}");
    assert!(coloured.contains("\x1b[32mpm\x1b[0m"), "{coloured:?}");
    assert!(
        verbose.starts_with(&format!("rules at {BASE}\n")),
        "{verbose}"
    );
}

#[test]
fn unreadable_rules_are_a_red_line_and_the_errors_as_a_list() {
    let rules = Rules {
        base: BASE.to_owned(),
        readable: false,
        default: None,
        owners: None,
        verdict_authors: None,
        rules: Vec::new(),
        errors: vec![
            RuleError {
                source: "factory/GENESIS.md",
                code: "mark_missing",
                rule: None,
            },
            RuleError {
                source: "factory/merge-gate/gate.toml",
                code: "effect_invalid",
                rule: Some(RuleAt::Id("a".to_owned())),
            },
            RuleError {
                source: "factory/merge-gate/gate.toml",
                code: "rule_id_invalid",
                rule: Some(RuleAt::Position(2)),
            },
        ],
    };

    assert_eq!(
        rules.pretty(&style(false, false)),
        "✗ the rules at 5ffddbd cannot be read, so the gate sends every pull request to the owner\n\
         \n  - factory/GENESIS.md: mark_missing\
         \n  - factory/merge-gate/gate.toml: effect_invalid, rule a\
         \n  - factory/merge-gate/gate.toml: rule_id_invalid, rule 2\n"
    );
    assert!(rules
        .pretty(&style(true, false))
        .starts_with("\x1b[31m✗ the rules"));
}
