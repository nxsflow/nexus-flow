//! The screens of `nxs request list` and `show` (NXS-333, card B10): `list` grouped into
//! incoming and outgoing, each request a row of key, `from → to`, status sign and title with its
//! comment count and age dimmed; `show` a header line, the title, the body, the thread as a
//! conversation and the linked tickets, or a hint to link one.

use super::{Entry, Goal, Listed, Row, Shown, Ticket};
use crate::cmd::repository::Row as RepositoryRow;
use crate::output::{Render, Style};

/// 2026-12-05T12:00:00Z.
const NOW: i64 = 1_796_472_000;

const AUTHOR: &str = "a91f000000000000000000000000000000000000000000000000000000000002";
const OTHER: &str = "3e0d00000000000000000000000000000000000000000000000000000000009a";

fn style(color: bool, verbose: bool) -> Style {
    Style {
        color,
        width: 100,
        verbose,
        now: NOW,
    }
}

fn repository(name: &str) -> RepositoryRow {
    RepositoryRow {
        name: name.to_owned(),
        space: "9c1e0000000000000000000000000077".to_owned(),
        left: false,
        ticket_link: None,
    }
}

fn row(key: &str, direction: &'static str, status: &'static str, comments: u32) -> Row {
    let (from, to) = match direction {
        "incoming" => ("central-infra", "app"),
        _ => ("app", "central-infra"),
    };
    Row {
        id: "00112233445566778899aabbccddeeff".to_owned(),
        key: key.to_owned(),
        title: "Rotate the keys".to_owned(),
        from: repository(from),
        to: repository(to),
        direction,
        status,
        conflict: None,
        goal: None,
        opened_by: AUTHOR.to_owned(),
        opened_at: "2026-12-05T11:57:00Z".to_owned(),
        status_at: "2026-12-05T11:58:00Z".to_owned(),
        comments,
    }
}

fn shown(thread: Vec<Entry>, tickets: Option<Vec<Ticket>>) -> Shown {
    Shown {
        row: row("AP-7", "outgoing", "accepted", 1),
        body: "Rotate every key the relay holds.\n".to_owned(),
        thread,
        tickets,
    }
}

fn entry(kind: &str, status: Option<&'static str>, body: &str, author: &str, at: &str) -> Entry {
    Entry {
        id: "e0".to_owned(),
        kind: kind.to_owned(),
        status,
        body: body.to_owned(),
        author: author.to_owned(),
        at: at.to_owned(),
    }
}

#[test]
fn list_groups_incoming_then_outgoing_with_the_comments_and_age_last() {
    let mut old = row("AP-8", "outgoing", "open", 0);
    old.title = "A webhook endpoint".to_owned();
    old.opened_at = "2026-12-04T10:00:00Z".to_owned();
    let listed = Listed(vec![
        row("AP-7", "outgoing", "accepted", 1),
        row("CI-3", "incoming", "open", 2),
        old,
    ]);

    let screen = listed.pretty(&style(false, false));

    assert_eq!(
        screen,
        "Incoming\n\
         \x20 CI-3  central-infra → app  ○ open  Rotate the keys  2 comments · 3 min ago\n\
         \n\
         Outgoing\n\
         \x20 AP-7  app → central-infra  ● accepted  Rotate the keys  1 comment · 3 min ago\n\
         \x20 AP-8  app → central-infra  ○ open      A webhook endpoint  yesterday\n"
    );
}

#[test]
fn list_colours_the_status_signs_and_dims_the_comments_and_age() {
    let listed = Listed(vec![
        row("AP-1", "outgoing", "accepted", 0),
        row("AP-2", "outgoing", "done", 0),
        row("AP-3", "outgoing", "declined", 0),
    ]);

    let screen = listed.pretty(&style(true, false));

    assert!(screen.contains("\x1b[33m● accepted\x1b[0m"), "{screen:?}");
    assert!(screen.contains("\x1b[32m✓ done\x1b[0m"), "{screen:?}");
    assert!(screen.contains("\x1b[31m✗ declined\x1b[0m"), "{screen:?}");
    assert!(screen.contains("\x1b[2m3 min ago\x1b[0m"), "{screen:?}");
    assert!(screen.contains("\x1b[1mAP-1\x1b[0m"), "{screen:?}");
}

#[test]
fn an_empty_list_says_so() {
    assert_eq!(
        Listed(Vec::new()).pretty(&style(false, false)),
        "no requests\n"
    );
}

#[test]
fn show_is_a_header_the_title_the_body_the_thread_and_the_tickets() {
    let thread = vec![
        entry(
            "status",
            Some("accepted"),
            "",
            OTHER,
            "2026-12-04T10:00:00Z",
        ),
        entry(
            "comment",
            None,
            "Sounds good.\nI start today.\n",
            AUTHOR,
            "2026-12-05T11:57:00Z",
        ),
    ];
    let tickets = vec![Ticket {
        id: "ffeeddccbbaa99887766554433221100".to_owned(),
        title: "Rotate the relay's keys".to_owned(),
        relation: "waits".to_owned(),
        done: Some(true),
        on_main: Some(false),
    }];

    let screen = shown(thread, Some(tickets)).pretty(&style(false, false));

    assert_eq!(
        screen,
        "AP-7  app → central-infra  ● accepted\n\
         Rotate the keys\n\
         \n\
         Rotate every key the relay holds.\n\
         \n\
         Thread\n\
         \x20 yesterday  3e0d…9a  → accepted\n\
         \x20 3 min ago  a91f…02  Sounds good.\n\
         \x20                     I start today.\n\
         \n\
         Tickets\n\
         \x20 ffee…00  Rotate the relay's keys  waits · done\n"
    );
}

#[test]
fn show_underlines_the_title_in_bold() {
    let screen = shown(Vec::new(), Some(Vec::new())).pretty(&style(true, false));

    assert_eq!(
        screen.lines().nth(1),
        Some("\x1b[1;4mRotate the keys\x1b[0m")
    );
}

#[test]
fn show_without_tickets_hints_how_to_link_one() {
    let screen = shown(Vec::new(), Some(Vec::new())).pretty(&style(false, false));

    assert!(
        screen.ends_with("\nlink one: nxs request link AP-7 <ticket>\n"),
        "{screen}"
    );
    assert!(!screen.contains("Thread"), "{screen}");
}

#[test]
fn show_names_the_goal_and_verbose_adds_the_ids_and_times() {
    let mut request = shown(Vec::new(), None);
    request.row.goal = Some(Goal {
        id: "g0".to_owned(),
        title: "Keys rotate by themselves".to_owned(),
        in_focus: true,
    });

    let plain = request.pretty(&style(false, false));
    let verbose = request.pretty(&style(false, true));

    assert!(
        plain.contains("\nfor the goal Keys rotate by themselves, in focus\n"),
        "{plain}"
    );
    assert!(
        !plain.contains("00112233445566778899aabbccddeeff"),
        "{plain}"
    );
    assert!(!plain.contains("link one"), "{plain}");
    assert!(
        verbose.contains("  id          00112233445566778899aabbccddeeff\n"),
        "{verbose}"
    );
    assert!(
        verbose.contains(&format!("  opened by   {AUTHOR}\n")),
        "{verbose}"
    );
    assert!(
        verbose.contains("  opened      2026-12-05T11:57:00Z\n"),
        "{verbose}"
    );
}
