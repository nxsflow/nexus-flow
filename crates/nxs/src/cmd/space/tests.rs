//! The screens of `nxs space create-coordination`, `join-coordination` and `leave-coordination`
//! (NXS-333, G1): one `✓` line naming the space in full, since another repository joins by it,
//! then this repository's record, and what to do next.

use super::{Printed, Verb};
use crate::cmd::repository::Row;
use crate::output::{Render, Style};

const SPACE: &str = "4b2a0000000000000000000000000011";

fn style() -> Style {
    Style {
        color: false,
        width: 100,
        verbose: false,
        now: 0,
    }
}

fn printed(verb: Verb, written: bool, repository: bool) -> Printed {
    Printed {
        coordination: SPACE.to_owned(),
        written,
        repository: repository.then(|| Row {
            name: "app".to_owned(),
            space: "9c1e0000000000000000000000000077".to_owned(),
            left: matches!(verb, Verb::Leave),
            ticket_link: None,
        }),
        verb,
    }
}

#[test]
fn create_is_a_tick_the_record_the_admin_warning_and_the_commit() {
    assert_eq!(
        printed(Verb::Create, true, true).pretty(&style()),
        format!(
            "✓ created the coordination space {SPACE}\n\
             \n  repository  app\
             \n  space       9c1e…\n\
             \n! this device is the space's only admin: add a second admin device\
             \nnext: git commit nexus-flow.toml\n"
        )
    );
}

#[test]
fn join_ticks_when_it_wrote_and_says_so_when_it_did_not() {
    let joined = printed(Verb::Join, true, true).pretty(&style());
    let again = printed(Verb::Join, false, true).pretty(&style());

    assert!(
        joined.starts_with(&format!("✓ joined the coordination space {SPACE}\n\n")),
        "{joined}"
    );
    assert!(
        joined.ends_with("\nnext: git commit nexus-flow.toml\n"),
        "{joined}"
    );
    assert!(
        again.starts_with(&format!(
            "○ nexus-flow.toml already names the coordination space {SPACE}; nothing was written\n\n"
        )),
        "{again}"
    );
    assert!(!again.contains("next:"), "{again}");
}

#[test]
fn leave_marks_the_record_left_or_says_there_was_none() {
    let left = printed(Verb::Leave, true, true).pretty(&style());
    let none = printed(Verb::Leave, true, false).pretty(&style());

    assert_eq!(
        left,
        format!(
            "✓ left the coordination space {SPACE}\n\
             \n  repository  app, left\
             \n  space       9c1e…\n\
             \nnext: git commit nexus-flow.toml\n"
        )
    );
    assert_eq!(
        none,
        format!(
            "✓ left the coordination space {SPACE}\n\
             \nthe space held no record of this repository\n\
             \nnext: git commit nexus-flow.toml\n"
        )
    );
}
