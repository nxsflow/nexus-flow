//! The screen of `nxs merge-gate decide` (NXS-333, G1): a first line with the decision and the
//! status in colour and the description, then the reasons as a list; the commits and the owner's
//! approval only with `-v`.

use super::{Decision, ReasonOut};
use crate::output::{Render, Style};

fn style(color: bool, verbose: bool) -> Style {
    Style {
        color,
        width: 100,
        verbose,
        now: 0,
    }
}

fn reason(code: &'static str) -> ReasonOut {
    ReasonOut {
        code,
        errors: None,
        detail: None,
        paths: None,
        by: None,
        rule: None,
        reason: None,
        rules: None,
    }
}

fn decision(decision: &'static str, status: &'static str) -> Decision {
    Decision {
        base: "b".repeat(40),
        head: "h".repeat(40),
        decision,
        reasons: vec![
            ReasonOut {
                paths: Some(vec![
                    ".github/CODEOWNERS".to_owned(),
                    "Cargo.toml".to_owned(),
                ]),
                ..reason("codeowners")
            },
            ReasonOut {
                rule: Some("docs-only".to_owned()),
                reason: Some("only docs change".to_owned()),
                ..reason("applies")
            },
        ],
        owner_approved: false,
        status,
        description: "the owner reviews this pull request".to_owned(),
    }
}

#[test]
fn the_decision_and_status_first_then_the_reasons_as_a_list() {
    assert_eq!(
        decision("owner", "pending").pretty(&style(false, false)),
        "owner · pending  the owner reviews this pull request\n\
         \n  - codeowners: CODEOWNERS covers .github/CODEOWNERS, Cargo.toml\
         \n  - applies: rule docs-only: only docs change\n"
    );
}

#[test]
fn the_decision_and_status_are_coloured() {
    let owner = decision("owner", "pending").pretty(&style(true, false));
    let pm = decision("pm", "success").pretty(&style(true, false));

    assert!(
        owner.starts_with("\x1b[33mowner\x1b[0m · \x1b[33mpending\x1b[0m  "),
        "{owner:?}"
    );
    assert!(
        pm.starts_with("\x1b[32mpm\x1b[0m · \x1b[32msuccess\x1b[0m  "),
        "{pm:?}"
    );
}

#[test]
fn verbose_adds_the_commits_and_the_owners_approval() {
    let screen = decision("owner", "pending").pretty(&style(false, true));

    assert!(
        screen.contains(&format!("\n  base            {}\n", "b".repeat(40))),
        "{screen}"
    );
    assert!(
        screen.contains(&format!("\n  head            {}\n", "h".repeat(40))),
        "{screen}"
    );
    assert!(screen.contains("\n  owner approved  no\n"), "{screen}");
}
