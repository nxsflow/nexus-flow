//! The helpers the command modules build their pretty screens from (NXS-330).

use super::Style;
use crate::output::Format;
use crate::{Terminal, Zone};

/// 2026-12-05T12:00:00Z.
const NOW: i64 = 1_796_472_000;

/// Colour on, 40 columns wide.
fn colour() -> Style {
    Style {
        color: true,
        width: 40,
        verbose: false,
        now: NOW,
        zone: Zone::Fixed(0),
    }
}

/// Colour off, 40 columns wide.
fn plain() -> Style {
    Style {
        color: false,
        ..colour()
    }
}

#[test]
fn a_key_is_bold() {
    assert_eq!(colour().key("NXS-330"), "\x1b[1mNXS-330\x1b[0m");
    assert_eq!(plain().key("NXS-330"), "NXS-330");
}

#[test]
fn text_is_dimmed() {
    assert_eq!(colour().dim("2 h ago"), "\x1b[2m2 h ago\x1b[0m");
    assert_eq!(plain().dim("2 h ago"), "2 h ago");
}

#[test]
fn each_type_has_its_colour() {
    let s = colour();
    assert_eq!(s.kind("bug"), "\x1b[31mbug\x1b[0m");
    assert_eq!(s.kind("feature"), "\x1b[35mfeature\x1b[0m");
    assert_eq!(s.kind("chore"), "\x1b[36mchore\x1b[0m");
    assert_eq!(s.kind("epic"), "\x1b[35mepic\x1b[0m");
    assert_eq!(s.kind("question"), "\x1b[36mquestion\x1b[0m");
    assert_eq!(s.kind("task"), "task");
    assert_eq!(plain().kind("bug"), "bug");
}

#[test]
fn each_status_has_its_sign_and_colour() {
    let s = colour();
    assert_eq!(s.status("open"), "○ open");
    assert_eq!(s.status("in_progress"), "\x1b[33m● in progress\x1b[0m");
    assert_eq!(s.status("closed"), "\x1b[32m✓ done\x1b[0m");
    assert_eq!(s.status("blocked"), "\x1b[31m✗ blocked\x1b[0m");
    assert_eq!(s.status("deferred"), "\x1b[2m◌ deferred\x1b[0m");
    assert_eq!(s.status("pinned"), "pinned");
    assert_eq!(plain().status("in_progress"), "● in progress");
}

#[test]
fn p0_is_red_p1_yellow_the_rest_plain_and_none_a_dim_dash() {
    let s = colour();
    assert_eq!(s.priority(Some(0)), "\x1b[31mP0\x1b[0m");
    assert_eq!(s.priority(Some(1)), "\x1b[33mP1\x1b[0m");
    assert_eq!(s.priority(Some(2)), "P2");
    assert_eq!(s.priority(Some(4)), "P4");
    assert_eq!(s.priority(None), "\x1b[2m–\x1b[0m");
}

#[test]
fn a_title_is_cut_with_an_ellipsis_to_fit() {
    let s = plain();
    assert_eq!(s.truncate("Show a ticket", 20), "Show a ticket");
    assert_eq!(s.truncate("Show a ticket", 13), "Show a ticket");
    assert_eq!(s.truncate("Show a ticket", 8), "Show a …");
    assert_eq!(s.truncate("Größe ändern", 6), "Größe…");
    assert_eq!(s.truncate("Show", 1), "…");
    assert_eq!(s.truncate("Show", 0), "");
}

#[test]
fn truncation_counts_only_what_shows_and_keeps_the_colour_closed() {
    let s = colour();
    assert_eq!(s.truncate(&s.kind("feature"), 4), "\x1b[35mfea…\x1b[0m");
    assert_eq!(s.truncate(&s.kind("bug"), 3), "\x1b[31mbug\x1b[0m");
}

#[test]
fn a_table_aligns_its_columns_and_cuts_only_the_last_to_the_width() {
    let s = plain();
    let rows = vec![
        vec![
            "NXS-1".to_owned(),
            "P2".to_owned(),
            "A short title".to_owned(),
        ],
        vec![
            "NXS-330".to_owned(),
            "P0".to_owned(),
            "A title far too long to fit the forty columns".to_owned(),
        ],
    ];

    assert_eq!(
        s.table(&rows),
        "NXS-1    P2  A short title\nNXS-330  P0  A title far too long to fi…\n"
    );
}

#[test]
fn a_table_aligns_coloured_cells_by_what_shows() {
    let s = colour();
    let rows = vec![
        vec![s.key("NXS-1"), "a".to_owned()],
        vec![s.key("NXS-330"), "b".to_owned()],
    ];

    assert_eq!(
        s.table(&rows),
        "\x1b[1mNXS-1\x1b[0m    a\n\x1b[1mNXS-330\x1b[0m  b\n"
    );
}

#[test]
fn a_table_never_cuts_a_key() {
    let s = Style {
        width: 10,
        ..plain()
    };
    let rows = vec![vec!["NXS-330".to_owned(), "A title".to_owned()]];

    assert_eq!(s.table(&rows), "NXS-330  …\n");
}

#[test]
fn a_time_is_told_relative_to_now_and_as_its_date_from_a_week_on() {
    let s = plain();
    let at = |ago: i64| instant(NOW - ago);
    assert_eq!(s.ago(&at(30)), "just now");
    assert_eq!(s.ago(&at(12 * 60)), "12 min ago");
    assert_eq!(s.ago(&at(2 * 3600)), "2 h ago");
    assert_eq!(s.ago(&at(30 * 3600)), "yesterday");
    assert_eq!(s.ago(&at(3 * 86_400)), "3 days ago");
    assert_eq!(s.ago(&at(7 * 86_400)), "2026-11-28");
    assert_eq!(s.ago("2026-12-05T13:00:00+02:00"), "1 h ago");
    assert_eq!(s.ago("2026-12-05T11:48:00.000250Z"), "12 min ago");
    assert_eq!(s.ago("2026-12-01"), "4 days ago");
    assert_eq!(
        s.ago("2026-12-09"),
        "2026-12-09",
        "a time to come is its date"
    );
    assert_eq!(s.ago("soon"), "soon", "what is no time stays as it is");
}

#[test]
fn a_time_is_told_in_the_terminals_zone_to_the_minute() {
    let s = Style {
        zone: Zone::Fixed(3600),
        ..plain()
    };
    assert_eq!(s.local("2026-12-05T05:06:59Z"), "2026-12-05 06:06");
    assert_eq!(
        s.local("2026-12-07T14:15:16.487329121Z"),
        "2026-12-07 15:15",
        "a fraction of a second is dropped"
    );
    assert_eq!(s.local("2026-12-05T23:30:00Z"), "2026-12-06 00:30");
    assert_eq!(s.local("2026-12-05T13:00:00+02:00"), "2026-12-05 12:00");
    let west = Style {
        zone: Zone::Fixed(-5 * 3600),
        ..plain()
    };
    assert_eq!(west.local("2026-12-05T02:00:00Z"), "2026-12-04 21:00");
    assert_eq!(s.local("soon"), "soon", "what is no time stays as it is");
}

/// `seconds` after the epoch as an RFC 3339 instant in UTC, for the times above.
fn instant(seconds: i64) -> String {
    let base = NOW - 12 * 3600; // 2026-12-05T00:00:00Z
    let day = (seconds - base).div_euclid(86_400);
    let clock = (seconds - base).rem_euclid(86_400);
    let date = match day {
        0 => "2026-12-05",
        -1 => "2026-12-04",
        -2 => "2026-12-03",
        -3 => "2026-12-02",
        -7 => "2026-11-28",
        _ => unreachable!("no test needs day {day}"),
    };
    format!(
        "{date}T{:02}:{:02}:{:02}Z",
        clock / 3600,
        clock % 3600 / 60,
        clock % 60
    )
}

#[test]
fn a_footer_is_a_dim_line_after_a_blank_one() {
    assert_eq!(colour().footer("3 tickets"), "\n\x1b[2m3 tickets\x1b[0m\n");
    assert_eq!(plain().footer("3 tickets"), "\n3 tickets\n");
}

#[test]
fn a_hint_names_what_to_do_and_the_command() {
    assert_eq!(
        colour().hint("take one", "nxs ticket claim NXS-323"),
        "\x1b[2mtake one:\x1b[0m nxs ticket claim NXS-323\n"
    );
    assert_eq!(
        plain().hint("take one", "nxs ticket claim NXS-323"),
        "take one: nxs ticket claim NXS-323\n"
    );
}

#[test]
fn a_warning_is_yellow_in_pretty_and_as_before_otherwise() {
    assert_eq!(
        Format::Pretty(colour()).warning("taken"),
        "\x1b[33m! taken\x1b[0m\n"
    );
    assert_eq!(Format::Pretty(plain()).warning("taken"), "! taken\n");
    assert_eq!(Format::Json.warning("taken"), "warning: taken\n");
    assert_eq!(Format::Md.warning("taken"), "warning: taken\n");
}

#[test]
fn the_style_of_a_terminal_carries_its_colour_width_and_verbose() {
    let terminal = Terminal {
        stdout: true,
        color: false,
        width: 72,
        zone: Zone::Fixed(3600),
    };

    let style = Style::new(terminal, true);

    assert!(!style.color);
    assert_eq!(style.width, 72);
    assert!(style.verbose);
    assert_eq!(style.zone, Zone::Fixed(3600));
}

#[test]
fn ok_is_green() {
    assert_eq!(colour().ok("✓ Recorded"), "\x1b[32m✓ Recorded\x1b[0m");
    assert_eq!(plain().ok("✓ Recorded"), "✓ Recorded");
}

#[test]
fn caution_is_yellow() {
    assert_eq!(colour().caution("! taken"), "\x1b[33m! taken\x1b[0m");
    assert_eq!(plain().caution("! taken"), "! taken");
}

#[test]
fn a_ticket_in_a_list_is_cyan() {
    assert_eq!(colour().ticket("NXS-330"), "\x1b[36mNXS-330\x1b[0m");
    assert_eq!(plain().ticket("NXS-330"), "NXS-330");
}

#[test]
fn a_title_is_bold_and_underlined() {
    assert_eq!(colour().title("Decisions"), "\x1b[1;4mDecisions\x1b[0m");
    assert_eq!(plain().title("Decisions"), "Decisions");
}

#[test]
fn failed_is_red() {
    assert_eq!(colour().failed("✗ refused"), "\x1b[31m✗ refused\x1b[0m");
    assert_eq!(plain().failed("✗ refused"), "✗ refused");
}
