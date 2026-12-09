//! `nxs ticket history` in a terminal (NXS-367): the key and where the ticket comes from; a line
//! per change with its time in the local zone to the minute, its author and a human name for the
//! change, such as "title changed", where v1 wrote `task/item/set/title`; and the wait for R6 as a
//! footer. The ops v1 wrote when it created a ticket, one per field and all with the creator's
//! author and time, fold into one "created" line. The value a change set (NXS-366) follows its
//! name as the last column, on one line and cut to the width.

use super::{ChangeRow, HistoryRecord, ValueRow};
use crate::output::{Style, Zone};

/// The indent of a change's line.
const INDENT: &str = "  ";

/// `record` as `history` prints it in a terminal, its times told in `zone`.
pub(super) fn screen(record: &HistoryRecord, style: &Style, zone: Zone) -> String {
    let from = match (&record.v1_id, &record.v1) {
        (Some(v1_id), Some(_)) => format!("moved from v1 as {v1_id}"),
        _ => "made in v2".to_owned(),
    };
    let mut text = format!("{}  {}\n", style.key(&record.key), style.dim(&from));
    let changes = record.v1.as_deref().unwrap_or_default();
    if !changes.is_empty() {
        let rows: Vec<Vec<String>> = lines(changes)
            .into_iter()
            .map(|(change, name)| row(change, &name, style, zone))
            .collect();
        text.push('\n');
        text.push_str(&style.table(&rows));
    }
    text.push_str(&style.footer(&format!(
        "The changes made in v2 wait for {} (who signed a change).",
        record.waits_for
    )));
    text
}

/// Each line of the screen: the change it shows and its name. The first change and the ones
/// right after it that share its author, time and outcome are the ticket's creation, one line.
fn lines(changes: &[ChangeRow]) -> Vec<(&ChangeRow, String)> {
    let Some(first) = changes.first() else {
        return Vec::new();
    };
    let created = 1 + changes[1..]
        .iter()
        .take_while(|c| {
            first.wall_clock.is_some()
                && c.wall_clock == first.wall_clock
                && c.author == first.author
                && c.outcome == first.outcome
        })
        .count();
    std::iter::once((first, "created".to_owned()))
        .chain(changes[created..].iter().map(|c| (c, name(&c.kind))))
        .collect()
}

/// A line's cells: its time, its author and its change, with what the move did when it did not
/// apply it.
fn row(change: &ChangeRow, name: &str, style: &Style, zone: Zone) -> Vec<String> {
    let when = change
        .wall_clock
        .as_deref()
        .map_or_else(|| "–".to_owned(), |at| style.local_in(at, zone));
    let what = match outcome(&change.outcome) {
        Some(outcome) => format!("{name} {}", style.dim(&format!("({outcome})"))),
        None => name.to_owned(),
    };
    let mut cells = vec![
        format!("{INDENT}{}", style.dim(&when)),
        change.author.clone().unwrap_or_else(|| "–".to_owned()),
        what,
    ];
    cells.extend(value(change, name));
    cells
}

/// The value a line shows after its change: the value the op wrote, on one line; none for the
/// creation, which folds several ops, and for an op that wrote none or an empty one.
fn value(change: &ChangeRow, name: &str) -> Option<String> {
    let value = match change.value.as_ref().filter(|_| name != "created")? {
        ValueRow::Text(text) => text.clone(),
        ValueRow::Entry { value, label: None } => value.clone(),
        ValueRow::Entry {
            value,
            label: Some(label),
        } => format!("{value} ({label})"),
    };
    let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
    (!value.is_empty()).then_some(value)
}

/// What the move did with an op it did not apply, in words; `None` for an applied op.
fn outcome(outcome: &str) -> Option<&str> {
    match outcome {
        "applied" => None,
        "noEffect" => Some("no effect"),
        "lateConflict" => Some("late conflict"),
        other => Some(other),
    }
}

/// The human name of the v1 op `kind`, its domain, target, op and field joined by `/`; a kind
/// with no name is shown as it is.
fn name(kind: &str) -> String {
    let parts: Vec<&str> = kind.split('/').collect();
    let [_, target, op, field] = parts[..] else {
        return kind.to_owned();
    };
    let named = match (target, op) {
        ("item", "create") => "created",
        ("item", "set") => return format!("{} changed", item_field(field)),
        ("edge", "add") => "link added",
        ("edge", "remove") => "link removed",
        ("label", "add") => "label added",
        ("label", "remove") => "label removed",
        ("note", "note_add") => "note added",
        ("note", "set") if field == "deleted" => "note redacted",
        ("thread_link", "add") => "thread link added",
        ("thread_link", "remove") => "thread link removed",
        ("chunk", "append") => "chunk appended",
        ("chunk", "supersede") => "chunk superseded",
        ("field", "set") => "custom field set",
        ("field", "add") => "custom field entry added",
        ("field", "remove") => "custom field entry removed",
        _ => return kind.to_owned(),
    };
    named.to_owned()
}

/// A ticket field as a person names it: "done-when" for `completion_criterion`, "holder" for
/// `assignee`; a field with no name of its own with its underscores as spaces.
fn item_field(field: &str) -> String {
    match field {
        "completion_criterion" => "done-when",
        "due" => "due date",
        "defer_until" => "defer date",
        "assignee" => "holder",
        "deleted" => "deleted flag",
        "archived" => "archived flag",
        "closed_at" => "close time",
        other => return other.replace('_', " "),
    }
    .to_owned()
}
