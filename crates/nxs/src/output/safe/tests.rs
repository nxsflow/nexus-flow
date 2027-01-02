//! [`terminal_safe`]: the pretty format's own colour codes, line breaks and tabs stay; every other
//! control character and each bidirectional control prints as its escape.

use super::terminal_safe;
use crate::output::Style;

fn coloured() -> Style {
    Style {
        color: true,
        width: 80,
        verbose: false,
        now: 0,
    }
}

#[test]
fn the_styles_colour_codes_line_breaks_and_tabs_stay() {
    let style = coloured();
    let text = format!(
        "{} {} {} {} {} {} {} {}\n\tGrüße 🙂 Ünïcödé\n",
        style.title("t"),
        style.key("k"),
        style.dim("d"),
        style.ok("o"),
        style.failed("f"),
        style.caution("c"),
        style.ticket("i"),
        style.kind("epic"),
    );
    assert_eq!(terminal_safe(&text), text);
}

#[test]
fn every_other_escape_sequence_and_control_character_prints_escaped() {
    let text = "a\x1b[2Jb\x1b]0;t\x07c\x1b[8md\re\x1b[1;31mf\x1b\u{0}\u{7f}\u{85}";
    assert_eq!(
        terminal_safe(text),
        "a\\u{1b}[2Jb\\u{1b}]0;t\\u{7}c\\u{1b}[8md\\u{d}e\\u{1b}[1;31mf\\u{1b}\\u{0}\\u{7f}\\u{85}"
    );
}

#[test]
fn bidirectional_controls_print_escaped() {
    let text = "\u{202e}a\u{202c}\u{2066}b\u{2069}\u{200f}\u{061c}";
    assert_eq!(
        terminal_safe(text),
        "\\u{202e}a\\u{202c}\\u{2066}b\\u{2069}\\u{200f}\\u{61c}"
    );
}

#[test]
fn escaping_twice_changes_nothing_more() {
    let style = coloured();
    let once = terminal_safe(&format!("{}\x1b[2J\r\u{202e}", style.ok("x")));
    assert_eq!(terminal_safe(&once), once);
}

#[test]
fn windows_line_endings_print_as_line_breaks() {
    assert_eq!(
        terminal_safe("First line.\r\nSecond line.\r\n"),
        "First line.\nSecond line.\n"
    );
}

#[test]
fn a_carriage_return_not_before_a_line_break_prints_escaped() {
    let text = terminal_safe("a\rb\r\r\nc\r");
    assert!(!text.contains('\r'), "{text:?}");
    assert_eq!(text, "a\\u{d}b\\u{d}\nc\\u{d}");
}
