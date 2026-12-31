//! The screen of `nxs repository list` (NXS-333, G1): each repository's name and a short space
//! id, a repository that left dimmed so; `-v` shows the space id in full.

use super::{Listed, Row};
use crate::output::{Render, Style};

fn style(color: bool, verbose: bool) -> Style {
    Style {
        color,
        width: 100,
        verbose,
        now: 0,
    }
}

fn listed() -> Listed {
    Listed(vec![
        Row {
            name: "app".to_owned(),
            space: "9c1e0000000000000000000000000077".to_owned(),
            left: false,
            ticket_link: None,
        },
        Row {
            name: "central-infra".to_owned(),
            space: "4b2a0000000000000000000000000011".to_owned(),
            left: true,
            ticket_link: None,
        },
    ])
}

#[test]
fn list_is_the_name_a_short_space_id_and_left_dimmed() {
    assert_eq!(
        listed().pretty(&style(false, false)),
        "app            9c1e…\ncentral-infra  4b2a…  left\n"
    );
    assert!(listed()
        .pretty(&style(true, false))
        .ends_with("  \x1b[2mleft\x1b[0m\n"));
}

#[test]
fn verbose_shows_the_space_id_in_full() {
    let screen = listed().pretty(&style(false, true));

    assert!(
        screen.starts_with("app            9c1e0000000000000000000000000077\n"),
        "{screen}"
    );
}

#[test]
fn no_repository_says_so() {
    assert_eq!(
        Listed(Vec::new()).pretty(&style(false, false)),
        "no repositories\n"
    );
}
