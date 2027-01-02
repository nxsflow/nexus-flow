//! `nxs factory history` and `nxs factory list` in a terminal (NXS-700). The history: the part
//! and its version, then each change, newest first, with its local time to the minute, the
//! member's short id, where the text came from when no person wrote it, and the versions it
//! went between; its reason, its proposal and ticket, and its diff in colour without fences. The
//! first version is one line with its size. The list: a row per part. What a member wrote is
//! printed through [`printable`], so it cannot steer the terminal.

use super::{Change, History, List};
use crate::cmd::pretty::{count, diff, printable, short};
use crate::output::{Style, Zone};

/// The indent of a change's reason and references.
const INDENT: &str = "  ";

/// The indent of a change's diff.
const DIFF_INDENT: &str = "    ";

/// `record` as `history` prints it in a terminal, its times told in `zone`.
pub(super) fn history(record: &History, style: &Style, zone: Zone) -> String {
    let target = printable(&record.target);
    let mut text = format!(
        "{}  {}\n",
        style.title(&format!("History of {target}")),
        style.dim(&format!("version {}", record.version))
    );
    if record.unrecorded {
        text.push_str(&style.caution("! Edited after the newest change, without a record."));
        text.push('\n');
    }
    if record.changes.is_empty() {
        text.push_str("\nNo change is recorded.\n");
        return text;
    }
    for change in &record.changes {
        text.push('\n');
        text.push_str(&self::change(change, style, zone));
    }
    text.push_str(&style.footer(&format!(
        "Print an earlier version: nxs factory show {target} --at <version>"
    )));
    text
}

/// One change: its line, its reason, its references and its diff; the first version without a
/// diff, its size on its line instead.
fn change(change: &Change, style: &Style, zone: Zone) -> String {
    let source = match change.source.as_str() {
        "person" => String::new(),
        other => style.dim(&format!(" ({})", printable(&other.replace('-', " ")))),
    };
    let versions = match &change.previous {
        Some(previous) => format!("{previous} → {}", change.version),
        None => format!(
            "first version {}, {}",
            change.version,
            count(added(&change.diff), "line", "lines")
        ),
    };
    let mut text = format!(
        "{}  {}{source}  {}\n",
        style.dim(&printable(&style.local_in(&change.at, zone))),
        short(style, &printable(&change.by)),
        style.dim(&printable(&versions)),
    );
    if change.gap {
        text.push_str(&format!(
            "{INDENT}{}\n",
            style.caution("! After a gap: the version before is not the change before's.")
        ));
    }
    for line in change.why.lines() {
        text.push_str(format!("{INDENT}{}", printable(line)).trim_end());
        text.push('\n');
    }
    let references: Vec<String> = [
        change.proposal.as_ref().map(|p| format!("proposal {p}")),
        change.ticket.as_ref().map(|t| format!("ticket {t}")),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !references.is_empty() {
        text.push_str(&format!(
            "{INDENT}{}\n",
            style.dim(&printable(&references.join(" · ")))
        ));
    }
    if change.previous.is_some() {
        text.push_str(&diff(style, &change.diff, DIFF_INDENT));
    }
    text
}

/// The lines a diff adds.
fn added(diff: &str) -> usize {
    diff.lines().filter(|l| l.starts_with('+')).count()
}

/// `record` as `list` prints it in a terminal, its times told in `zone`.
pub(super) fn list(record: &List, style: &Style, zone: Zone) -> String {
    if record.parts.is_empty() {
        return "The factory space holds no rules yet.\n".to_owned();
    }
    let none = || style.dim("–");
    let mut rows = vec![["  Part", "Version", "Changed", "By", "Open proposal"]
        .map(|h| style.dim(h))
        .to_vec()];
    for part in &record.parts {
        rows.push(vec![
            format!("  {}", printable(&part.target)),
            style.dim(&part.version),
            part.changed_at
                .as_deref()
                .map_or_else(none, |at| printable(&style.local_in(at, zone))),
            part.changed_by
                .as_deref()
                .map_or_else(none, |by| short(style, &printable(by))),
            part.open
                .as_deref()
                .map_or_else(none, |key| style.key(&printable(key))),
        ]);
    }
    format!(
        "{}\n\n{}{}",
        style.title(&format!("Factory parts ({})", record.parts.len())),
        style.table(&rows),
        style.footer("Print a part: nxs factory show <part>")
    )
}
