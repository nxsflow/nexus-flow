//! The menu's keys, at the seam that needs no terminal: bytes as a terminal sends them in raw mode
//! become keys, and keys move the selection, choose, explain a greyed entry, or cancel (RFC 0012,
//! "Which endpoints a build offers").

use super::{keys, Key, Menu, Step};
use crate::output::Style;

fn offered(stages: &[&str]) -> Vec<String> {
    stages.iter().map(|s| (*s).to_owned()).collect()
}

/// A beta build: it offers staging alone.
fn beta() -> Menu {
    Menu::new(offered(&["staging"]), None).expect("a stage is offered")
}

fn style(color: bool) -> Style {
    Style {
        color,
        width: 100,
        verbose: false,
        now: 0,
    }
}

#[test]
fn a_terminal_s_bytes_become_keys() {
    assert_eq!(keys(b"\x1b[A\x1b[B"), [Key::Up, Key::Down]);
    assert_eq!(
        keys(b"\x1bOA\x1bOB"),
        [Key::Up, Key::Down],
        "application mode"
    );
    assert_eq!(keys(b"\n"), [Key::Enter]);
    assert_eq!(keys(b"\r"), [Key::Enter]);
    assert_eq!(keys(b"\r\n"), [Key::Enter], "one Enter, not two");
    assert_eq!(keys(b"\x1b"), [Key::Esc], "a lone Esc");
    assert_eq!(keys(b"\x03"), [Key::Interrupt], "Ctrl-C");
    assert_eq!(keys(b"\x04"), [Key::Interrupt], "Ctrl-D");
    assert_eq!(keys(b"c"), [Key::Char('c')]);
    assert_eq!(
        keys(b"\x1b[1;5A\x1b[C"),
        [Key::Up],
        "a sequence with parameters is read whole, and one the menu does not use is dropped"
    );
    assert_eq!(keys(b"\x1b[B\n"), [Key::Down, Key::Enter]);
}

#[test]
fn up_and_down_move_the_selection_and_stop_at_either_end() {
    let mut menu = Menu::new(offered(&["staging", "prod"]), None).unwrap();
    assert_eq!(menu.selected(), 0);

    assert_eq!(menu.press(Key::Up), Step::Ignored);
    assert_eq!(menu.selected(), 0);
    assert_eq!(menu.press(Key::Down), Step::Moved);
    assert_eq!(menu.press(Key::Down), Step::Moved);
    assert_eq!(menu.selected(), 2, "the greyed entry can be selected");
    assert_eq!(menu.press(Key::Down), Step::Ignored);
    assert_eq!(menu.press(Key::Up), Step::Moved);
    assert_eq!(menu.selected(), 1);
}

#[test]
fn enter_takes_the_selected_stage() {
    let mut menu = Menu::new(offered(&["staging", "prod"]), None).unwrap();
    menu.press(Key::Down);

    assert_eq!(menu.press(Key::Enter), Step::Chosen("prod".to_owned()));
}

#[test]
fn the_stage_nexus_flow_toml_names_is_preselected_when_the_build_offers_it() {
    let menu = Menu::new(offered(&["staging", "prod"]), Some("prod")).unwrap();
    assert_eq!(menu.selected(), 1);

    let menu = Menu::new(offered(&["staging"]), Some("prod")).unwrap();
    assert_eq!(menu.selected(), 0, "else the first the build offers");

    let menu = Menu::new(offered(&["prod"]), None).unwrap();
    assert_eq!(menu.selected(), 1, "a stable build preselects manufakt.io");
}

#[test]
fn a_build_that_offers_no_stage_has_no_menu() {
    assert!(Menu::new(Vec::new(), None).is_none());
}

#[test]
fn enter_on_a_stage_the_build_does_not_offer_says_why_and_keeps_the_menu() {
    let mut menu = beta();
    menu.press(Key::Down);

    assert_eq!(
        menu.press(Key::Enter),
        Step::Explained(
            "manufakt.io comes with stable builds. This build syncs through staging.".to_owned()
        )
    );
    assert_eq!(menu.selected(), 1, "the menu stays where it was");
    menu.press(Key::Up);
    assert_eq!(menu.press(Key::Enter), Step::Chosen("staging".to_owned()));
}

#[test]
fn on_a_stable_build_staging_says_why_it_is_greyed() {
    let mut menu = Menu::new(offered(&["prod"]), None).unwrap();
    menu.press(Key::Up);

    assert_eq!(
        menu.press(Key::Enter),
        Step::Explained(
            "staging.manufakt.io comes with alpha and beta builds. This build syncs through manufakt.io.".to_owned()
        )
    );
}

#[test]
fn enter_on_your_own_url_says_it_is_not_supported_yet() {
    let mut menu = beta();
    menu.press(Key::Down);
    menu.press(Key::Down);

    assert_eq!(
        menu.press(Key::Enter),
        Step::Explained(
            "Not supported in this flow yet. `nxs sync --relay <url>` sets a relay without sign-in."
                .to_owned()
        )
    );
}

#[test]
fn esc_and_ctrl_c_cancel() {
    assert_eq!(beta().press(Key::Esc), Step::Cancelled);
    assert_eq!(beta().press(Key::Interrupt), Step::Cancelled);
}

#[test]
fn any_other_key_does_nothing() {
    let mut menu = beta();
    assert_eq!(menu.press(Key::Char('x')), Step::Ignored);
    assert_eq!(menu.selected(), 0);
}

#[test]
fn the_screen_shows_every_entry_with_the_selection_and_greys_what_the_build_does_not_offer() {
    let mut menu = beta();

    let plain = menu.screen(&style(false), None).join("\n");
    assert_eq!(
        plain,
        "Where should this repository sync?\n\
         \n\
         \u{276f} staging.manufakt.io\n  \
         manufakt.io (stable builds)\n  \
         Your own URL (not supported yet)\n\
         \n\
         \u{2191}\u{2193} to move, Enter to choose, Esc to cancel"
    );

    menu.press(Key::Down);
    let said = "manufakt.io comes with stable builds. This build syncs through staging.";
    let coloured = menu.screen(&style(true), Some(said));
    assert_eq!(
        coloured[3], "\x1b[2m\u{276f} manufakt.io (stable builds)\x1b[0m",
        "{coloured:?}"
    );
    assert_eq!(coloured[2], "  staging.manufakt.io", "{coloured:?}");
    assert_eq!(coloured[6], said, "{coloured:?}");
    assert_eq!(
        menu.screen(&style(false), None).len(),
        menu.screen(&style(false), Some(said)).len() - 1,
        "what the menu says takes one line more"
    );
}
