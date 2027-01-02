//! `nxs ticket history` in a terminal (NXS-367): a line per change with its local time to the
//! minute, its author and a human name for the change; the lines v1 wrote when it created a
//! ticket folded into one "created" line.

use super::screen::screen;
use super::{ChangeRow, HistoryRecord};
use crate::output::{Render, Style, Zone};
use nexus_flow_facade::V1Value;
use serde_json::json;

/// One hour east of UTC, so 05:06Z is told as 06:06.
const EAST: Zone = Zone::Fixed(3600);

fn plain(width: usize) -> Style {
    Style {
        color: false,
        width,
        verbose: false,
        now: 0,
    }
}

/// The v1 op `kind` by `author` at `at`, with `outcome`.
fn op(kind: &str, author: &str, at: &str, outcome: &str) -> ChangeRow {
    ChangeRow {
        position: 0,
        origin: "op".to_owned(),
        kind: kind.to_owned(),
        author: Some(author.to_owned()),
        wall_clock: Some(at.to_owned()),
        lamport: 1,
        site: "1".to_owned(),
        outcome: outcome.to_owned(),
        value: None,
    }
}

fn applied(kind: &str, author: &str, at: &str) -> ChangeRow {
    op(kind, author, at, "applied")
}

fn moved(changes: Vec<ChangeRow>) -> HistoryRecord {
    HistoryRecord {
        key: "e5.2".to_owned(),
        id: "c2513ceb".to_owned(),
        v1_id: Some("p4zy.zafb".to_owned()),
        v1: Some(changes),
        waits_for: "R6",
    }
}

const CREATED: &str = "2026-12-07T14:15:16.487329121Z";

/// The six ops v1 wrote when it created a ticket, all by `ana` at [`CREATED`].
fn creation() -> Vec<ChangeRow> {
    [
        "task/item/set/type",
        "task/item/set/title",
        "task/item/set/status",
        "task/item/set/description",
        "task/item/set/priority",
        "task/edge/add/present",
    ]
    .iter()
    .map(|kind| applied(kind, "ana", CREATED))
    .collect()
}

const WAIT: &str = "The changes made in v2 wait for R6 (who signed a change).\n";

#[test]
fn the_six_lines_v1_wrote_for_a_new_ticket_fold_into_one_created_line() {
    let mut changes = creation();
    changes.push(applied(
        "task/item/set/status",
        "ana",
        "2026-12-07T14:15:16.584427373Z",
    ));
    changes.push(applied(
        "task/item/set/title",
        "benedikt",
        "2026-12-08T09:59:00Z",
    ));

    assert_eq!(
        screen(&moved(changes), &plain(80), EAST),
        format!(
            "e5.2  moved from v1 as p4zy.zafb\n\
             \n  \
             2026-12-07 15:15  ana       created\n  \
             2026-12-07 15:15  ana       status changed\n  \
             2026-12-08 10:59  benedikt  title changed\n\
             \n{WAIT}"
        )
    );
}

#[test]
fn a_create_op_and_the_sets_beside_it_fold_into_one_created_line() {
    let changes = vec![
        applied("task/item/create/", "ana", "2025-03-01T05:06:07Z"),
        applied("task/item/set/type", "ana", "2025-03-01T05:06:07Z"),
        applied("task/item/set/title", "ana", "2025-03-01T05:06:07Z"),
        applied("task/item/set/title", "ana", "2025-03-01T05:07:00Z"),
    ];

    assert_eq!(
        screen(&moved(changes), &plain(80), EAST),
        format!(
            "e5.2  moved from v1 as p4zy.zafb\n\
             \n  \
             2025-03-01 06:06  ana  created\n  \
             2025-03-01 06:07  ana  title changed\n\
             \n{WAIT}"
        )
    );
}

#[test]
fn only_the_ops_with_the_first_ops_author_time_and_outcome_fold() {
    let mut changes = creation();
    changes[3].outcome = "dropped".to_owned();
    changes[5].author = Some("ben".to_owned());

    assert_eq!(
        screen(&moved(changes), &plain(80), EAST),
        format!(
            "e5.2  moved from v1 as p4zy.zafb\n\
             \n  \
             2026-12-07 15:15  ana  created\n  \
             2026-12-07 15:15  ana  description changed (dropped)\n  \
             2026-12-07 15:15  ana  priority changed\n  \
             2026-12-07 15:15  ben  link added\n\
             \n{WAIT}"
        )
    );
}

#[test]
fn an_op_the_move_did_not_apply_says_what_the_move_did() {
    let at = "2025-03-01T05:06:07Z";
    let changes = vec![
        applied("task/item/create/", "ana", at),
        op(
            "task/item/set/title",
            "ben",
            "2025-03-02T05:06:07Z",
            "noEffect",
        ),
        op(
            "task/item/set/title",
            "ben",
            "2025-03-03T05:06:07Z",
            "withheld",
        ),
        op(
            "task/item/set/title",
            "ben",
            "2025-03-04T05:06:07Z",
            "lateConflict",
        ),
    ];

    assert_eq!(
        screen(&moved(changes), &plain(80), EAST),
        format!(
            "e5.2  moved from v1 as p4zy.zafb\n\
             \n  \
             2025-03-01 06:06  ana  created\n  \
             2025-03-02 06:06  ben  title changed (no effect)\n  \
             2025-03-03 06:06  ben  title changed (withheld)\n  \
             2025-03-04 06:06  ben  title changed (late conflict)\n\
             \n{WAIT}"
        )
    );
}

#[test]
fn each_v1_change_has_a_human_name() {
    let names = [
        ("task/item/set/type", "type changed"),
        ("task/item/set/title", "title changed"),
        ("task/item/set/description", "description changed"),
        ("task/item/set/design", "design changed"),
        ("task/item/set/completion_criterion", "done-when changed"),
        ("task/item/set/status", "status changed"),
        ("task/item/set/priority", "priority changed"),
        ("task/item/set/due", "due date changed"),
        ("task/item/set/defer_until", "defer date changed"),
        ("task/item/set/assignee", "holder changed"),
        ("task/item/set/closing_comment", "closing comment changed"),
        ("task/item/set/deleted", "deleted flag changed"),
        ("task/item/set/archived", "archived flag changed"),
        ("task/item/set/closed_at", "close time changed"),
        ("task/item/set/some_new_field", "some new field changed"),
        ("task/edge/add/present", "link added"),
        ("task/edge/remove/present", "link removed"),
        ("task/label/add/present", "label added"),
        ("task/label/remove/present", "label removed"),
        ("task/note/note_add/", "note added"),
        ("task/note/set/deleted", "note redacted"),
        ("task/thread_link/add/present", "thread link added"),
        ("task/thread_link/remove/present", "thread link removed"),
        ("task/chunk/append/", "chunk appended"),
        ("task/chunk/supersede/", "chunk superseded"),
        ("task/field/set/estimate", "custom field set"),
        ("task/field/add/reviewers", "custom field entry added"),
        ("task/field/remove/reviewers", "custom field entry removed"),
        ("task/widget/spin/fast", "task/widget/spin/fast"),
    ];
    let first = applied("task/item/create/", "ana", "2025-03-01T05:06:07Z");
    for (kind, name) in names {
        let changes = vec![first.clone(), applied(kind, "ana", "2025-03-02T05:06:07Z")];

        let text = screen(&moved(changes), &plain(80), EAST);

        assert!(
            text.contains(&format!("  2025-03-02 06:06  ana  {name}\n")),
            "{kind}: {text}"
        );
    }
}

#[test]
fn an_op_without_author_or_time_shows_a_dash() {
    let mut second = applied("task/item/set/title", "ana", "x");
    second.author = None;
    second.wall_clock = None;
    let changes = vec![
        applied("task/item/create/", "ana", "2025-03-01T05:06:07Z"),
        second,
    ];

    assert_eq!(
        screen(&moved(changes), &plain(80), EAST),
        format!(
            "e5.2  moved from v1 as p4zy.zafb\n\
             \n  \
             2025-03-01 06:06  ana  created\n  \
             –                 –    title changed\n\
             \n{WAIT}"
        )
    );
}

#[test]
fn a_moved_ticket_without_ops_shows_no_lines() {
    assert_eq!(
        screen(&moved(Vec::new()), &plain(80), EAST),
        format!("e5.2  moved from v1 as p4zy.zafb\n\n{WAIT}")
    );
}

#[test]
fn a_ticket_made_in_v2_says_so_and_names_the_wait() {
    let record = HistoryRecord {
        v1_id: None,
        v1: None,
        ..moved(Vec::new())
    };

    assert_eq!(
        screen(&record, &plain(80), EAST),
        format!("e5.2  made in v2\n\n{WAIT}")
    );
}

#[test]
fn in_colour_the_key_is_bold_and_the_time_and_the_rest_dim() {
    let style = Style {
        color: true,
        ..plain(80)
    };
    let changes = vec![applied("task/item/create/", "ana", "2025-03-01T05:06:07Z")];

    assert_eq!(
        screen(&moved(changes), &style, EAST),
        "\x1b[1me5.2\x1b[0m  \x1b[2mmoved from v1 as p4zy.zafb\x1b[0m\n\
         \n  \
         \x1b[2m2025-03-01 06:06\x1b[0m  ana  created\n\
         \n\x1b[2mThe changes made in v2 wait for R6 (who signed a change).\x1b[0m\n"
    );
}

#[test]
fn a_change_name_is_cut_to_the_width() {
    let changes = vec![
        applied("task/item/create/", "ana", "2025-03-01T05:06:07Z"),
        applied(
            "task/item/set/closing_comment",
            "ana",
            "2025-03-02T05:06:07Z",
        ),
    ];

    let text = screen(&moved(changes), &plain(30), EAST);

    assert!(text.contains("  2025-03-02 06:06  ana  clos…\n"), "{text}");
}

/// `change` with the value `value`.
fn with(value: &str, change: ChangeRow) -> ChangeRow {
    ChangeRow {
        value: Some(V1Value::Text(value.to_owned()).into()),
        ..change
    }
}

#[test]
fn a_change_shows_the_value_it_set_after_its_name() {
    let changes = vec![
        with(
            "Item",
            applied("task/item/create/", "ana", "2025-03-01T05:06:07Z"),
        ),
        with(
            "Queue writes",
            applied("task/item/set/title", "ana", "2025-03-02T05:06:07Z"),
        ),
        with(
            "1",
            op(
                "task/item/set/priority",
                "ben",
                "2025-03-03T05:06:07Z",
                "noEffect",
            ),
        ),
        applied("task/edge/add/present", "ben", "2025-03-04T05:06:07Z"),
    ];

    assert_eq!(
        screen(&moved(changes), &plain(80), EAST),
        format!(
            "e5.2  moved from v1 as p4zy.zafb\n\
             \n  \
             2025-03-01 06:06  ana  created\n  \
             2025-03-02 06:06  ana  title changed                 Queue writes\n  \
             2025-03-03 06:06  ben  priority changed (no effect)  1\n  \
             2025-03-04 06:06  ben  link added\n\
             \n{WAIT}"
        )
    );
}

#[test]
fn a_value_on_several_lines_is_shown_on_one_and_cut_to_the_width() {
    let changes = vec![
        applied("task/item/create/", "ana", "2025-03-01T05:06:07Z"),
        with(
            "First line\n\n  second line, which is long",
            applied("task/item/set/title", "ana", "2025-03-02T05:06:07Z"),
        ),
    ];

    let wide = screen(&moved(changes.clone()), &plain(80), EAST);
    let narrow = screen(&moved(changes), &plain(53), EAST);

    assert!(
        wide.contains(
            "  2025-03-02 06:06  ana  title changed  First line second line, which is long\n"
        ),
        "{wide}"
    );
    assert!(
        narrow.contains("  2025-03-02 06:06  ana  title changed  First line s…\n"),
        "{narrow}"
    );
}

#[test]
fn an_empty_value_shows_no_value() {
    let changes = vec![
        applied("task/item/create/", "ana", "2025-03-01T05:06:07Z"),
        with(
            "",
            applied("task/item/set/title", "ana", "2025-03-02T05:06:07Z"),
        ),
    ];

    let text = screen(&moved(changes), &plain(80), EAST);

    assert!(
        text.contains("  2025-03-02 06:06  ana  title changed\n"),
        "{text}"
    );
}

/// `change` with the list entry `value`, labelled `label`.
fn with_entry(value: &str, label: Option<&str>, change: ChangeRow) -> ChangeRow {
    ChangeRow {
        value: Some(
            V1Value::Entry {
                value: value.to_owned(),
                label: label.map(str::to_owned),
            }
            .into(),
        ),
        ..change
    }
}

#[test]
fn a_list_entry_is_its_value_and_label_in_json_and_on_the_screen() {
    let at = "2025-03-02T05:06:07Z";
    let labelled = with_entry(
        "ana",
        Some("work"),
        applied("task/field/add/reviewers", "ana", at),
    );
    let bare = with_entry("ben", None, applied("task/field/add/reviewers", "ana", at));

    assert_eq!(
        serde_json::to_value(&labelled).unwrap()["value"],
        json!({"value": "ana", "label": "work"})
    );
    assert_eq!(
        serde_json::to_value(&bare).unwrap()["value"],
        json!({"value": "ben"})
    );
    let first = applied("task/item/create/", "ana", "2025-03-01T05:06:07Z");
    let text = screen(&moved(vec![first, labelled, bare]), &plain(80), EAST);
    assert!(
        text.contains("  2025-03-02 06:06  ana  custom field entry added  ana (work)\n"),
        "{text}"
    );
    assert!(
        text.contains("  2025-03-02 06:06  ana  custom field entry added  ben\n"),
        "{text}"
    );
}

#[test]
fn md_names_each_op_and_field_and_gives_the_value_as_json() {
    let at = "2025-03-02T05:06:07Z";
    let changes = vec![
        applied("task/item/create/", "ana", at),
        with("Queue writes", applied("task/item/set/title", "ana", at)),
        with("1", applied("task/note/set/deleted", "ana", at)),
        with_entry(
            "ana",
            Some("work"),
            applied("task/field/add/reviewers", "ben", at),
        ),
        applied("task/edge/add/present", "ben", at),
        with("x", op("odd-kind", "ben", at, "dropped")),
    ];

    let md = moved(changes).markdown();

    assert!(
        md.contains(&format!(
            "- {at} ana: create (applied)\n\
             - {at} ana: set title: \"Queue writes\" (applied)\n\
             - {at} ana: set note.deleted: \"1\" (applied)\n\
             - {at} ben: add field.reviewers: {{\"label\":\"work\",\"value\":\"ana\"}} (applied)\n\
             - {at} ben: add edge.present (applied)\n\
             - {at} ben: odd-kind: \"x\" (dropped)\n"
        )),
        "{md}"
    );
}

#[test]
fn text_from_the_space_prints_with_its_control_characters_escaped() {
    let at = "2025-03-01T05:06:07Z";
    let hostile = "Queue \x1b[2J\x1b]0;owned\x07 writes \u{202e}now\u{202c} \u{61c}Grüße 🙂";
    let changes = vec![
        applied("task/item/create/", "ana", at),
        with(
            hostile,
            applied(
                "task/item/set/title",
                "b\x1b[8men\u{202e}",
                "2025-03-02T05:06:07Z",
            ),
        ),
    ];

    let text = crate::output::Format::Pretty(plain(400)).render(&moved(changes));

    for raw in ['\x1b', '\x07', '\r', '\u{202e}', '\u{202c}', '\u{61c}'] {
        assert!(
            !text.contains(raw),
            "{raw:?} reached the terminal in {text:?}"
        );
    }
    assert!(text.contains("Queue \\u{1b}[2J"), "{text}");
    assert!(text.contains("Grüße 🙂"), "{text}");
}
