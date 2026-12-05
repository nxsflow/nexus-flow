//! `nxs ticket next` in a terminal (NXS-331, card B2): its three tiers, each under a heading.
//! "In progress — claimed, can close" holds the claimed tickets that can close; "Started epics"
//! each claimed epic, or claimed ticket the rows after it name as their parent, with those open
//! children indented under it with `└`; "Ready" the rest. The holder stands at the right, and
//! the last line is a hint to claim the first ready ticket. JSON and Markdown print as the lanes
//! do.

use serde::Serialize;

use super::{Listed, Row};
use crate::output::{Render, Style};

/// What `next` prints: the lane, which a terminal shows in its tiers.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct Next(pub Listed);

impl Render for Next {
    fn markdown(&self) -> String {
        self.0.markdown()
    }

    fn pretty(&self, style: &Style) -> String {
        let rows = self.0.rows();
        if rows.is_empty() {
            return format!("{}\n", style.dim("nothing to take up"));
        }
        let tiers = tiers(rows);
        let titled = [
            ("In progress — claimed, can close", &tiers.closeable),
            ("Started epics", &tiers.epics),
            ("Ready", &tiers.ready),
        ];
        let lines: Vec<Line<'_>> = titled.iter().flat_map(|(_, t)| t.iter().copied()).collect();
        let columns = Columns::of(&lines);
        let mut text = String::new();
        for (heading, tier) in titled.iter().filter(|(_, t)| !t.is_empty()) {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(heading);
            text.push('\n');
            for line in tier.iter() {
                text.push_str(&columns.line(line, style));
            }
        }
        if let Some(first) = tiers.ready.first() {
            text.push('\n');
            text.push_str(&style.hint(
                "take one",
                &format!("nxs ticket claim {}", first.row.key),
            ));
        }
        text
    }
}

/// A row of the screen: the ticket, and whether it stands as an epic's child.
#[derive(Clone, Copy)]
struct Line<'a> {
    row: &'a Row,
    child: bool,
}

/// The rows of `next` in their tiers.
struct Tiers<'a> {
    closeable: Vec<Line<'a>>,
    epics: Vec<Line<'a>>,
    ready: Vec<Line<'a>>,
}

/// `rows` in their tiers: a claimed ticket is a started epic when it is an epic or the rows name
/// it as their parent, and each open row whose parent is a started epic stands under it.
fn tiers(rows: &[Row]) -> Tiers<'_> {
    let claimed = |r: &Row| r.status == "in_progress";
    let parent_of_some = |r: &Row| {
        rows.iter()
            .any(|c| !claimed(c) && c.parent.as_deref() == Some(r.key.as_str()))
    };
    let started: Vec<&Row> = rows
        .iter()
        .filter(|r| claimed(r) && (r.kind == "epic" || parent_of_some(r)))
        .collect();
    let under_epic = |r: &Row| {
        !claimed(r)
            && started
                .iter()
                .any(|e| r.parent.as_deref() == Some(e.key.as_str()))
    };
    let line = |row, child| Line { row, child };
    let mut epics = Vec::new();
    for epic in &started {
        epics.push(line(*epic, false));
        epics.extend(
            rows.iter()
                .filter(|r| under_epic(r) && r.parent.as_deref() == Some(epic.key.as_str()))
                .map(|r| line(r, true)),
        );
    }
    Tiers {
        closeable: rows
            .iter()
            .filter(|r| claimed(r) && !started.iter().any(|e| std::ptr::eq(*e, *r)))
            .map(|r| line(r, false))
            .collect(),
        epics,
        ready: rows
            .iter()
            .filter(|r| !claimed(r) && !under_epic(r))
            .map(|r| line(r, false))
            .collect(),
    }
}

/// How wide the screen's columns are, across the tiers, so they align from one tier to the
/// next and the title leaves room for the holder at the right.
struct Columns {
    key: usize,
    kind: usize,
    priority: usize,
    /// The widest holder, 0 when no ticket has one.
    holder: usize,
}

/// The two spaces before each tier's rows, and between two columns.
const GAP: &str = "  ";

impl Columns {
    fn of(lines: &[Line<'_>]) -> Columns {
        let widest = |cell: &dyn Fn(&Line<'_>) -> String| {
            lines
                .iter()
                .map(|l| cell(l).chars().count())
                .max()
                .unwrap_or(0)
        };
        Columns {
            key: widest(&key),
            kind: widest(&|l| l.row.kind.clone()),
            priority: widest(&|l| priority(l.row.priority)),
            holder: widest(&holder),
        }
    }

    /// `line` on the screen: key, type, priority, the title cut to its room, and the holder.
    fn line(&self, line: &Line<'_>, style: &Style) -> String {
        let padded = |painted: String, plain: String, width: usize| {
            format!("{painted}{}", " ".repeat(width - plain.chars().count()))
        };
        let shown_key = if line.child {
            format!("  └ {}", style.key(&line.row.key))
        } else {
            style.key(&line.row.key)
        };
        let mut text = [
            GAP.to_owned(),
            padded(shown_key, key(line), self.key),
            GAP.to_owned(),
            padded(style.kind(&line.row.kind), line.row.kind.clone(), self.kind),
            GAP.to_owned(),
            padded(
                style.priority(line.row.priority),
                priority(line.row.priority),
                self.priority,
            ),
            GAP.to_owned(),
        ]
        .concat();
        let before = 4 * GAP.len() + self.key + self.kind + self.priority;
        let holder = holder(line);
        if holder.is_empty() {
            let room = style.width.saturating_sub(before);
            text.push_str(&style.truncate(&line.row.title, room));
        } else {
            let room = style.width.saturating_sub(before + GAP.len() + self.holder);
            let title = style.truncate(&line.row.title, room);
            let width = room.max(title.chars().count());
            text.push_str(&padded(title.clone(), title, width));
            text.push_str(GAP);
            text.push_str(&style.dim(&holder));
        }
        text.push('\n');
        text
    }
}

/// A priority as the screen shows it, without its colour.
fn priority(priority: Option<i64>) -> String {
    priority.map_or_else(|| "–".to_owned(), |p| format!("P{p}"))
}

/// The key as the screen shows it, with the `└` of a child.
fn key(line: &Line<'_>) -> String {
    if line.child {
        format!("  └ {}", line.row.key)
    } else {
        line.row.key.clone()
    }
}

/// Who holds the ticket, or nothing.
fn holder(line: &Line<'_>) -> String {
    line.row
        .assignee
        .as_ref()
        .map_or_else(String::new, |h| h.name().to_owned())
}
